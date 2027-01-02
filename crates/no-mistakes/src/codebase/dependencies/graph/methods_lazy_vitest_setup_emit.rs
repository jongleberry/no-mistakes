impl DepGraph {
    fn emit_mapped_imports(
        &self,
        tests: &[PathBuf],
        project: &VitestSetupProject,
        known_files: &crate::fx::PathSet,
        overrides: Option<&VitestOverrides<'_>>,
        edges: &mut Vec<CanonicalEdge<NodeId, EdgeKind>>,
    ) -> EmittedAliases {
        // Walk each source once per project. Propagate each mapped target
        // back to all its importers, including cycles and shared setup chains.
        let mut pending = tests.to_vec();
        let mut parents: FxHashMap<PathBuf, Vec<PathBuf>> = fx_map();
        for (setup, _) in &project.setups {
            parents
                .entry(setup.clone())
                .or_default()
                .extend_from_slice(tests);
            pending.push(setup.clone());
        }
        let mut seen = crate::fx::PathSet::default();
        let mut mappings = Vec::new();
        while let Some(source) = pending.pop() {
            if !seen.insert(source.clone()) {
                continue;
            }
            let mut follow = |path: &Path| {
                parents
                    .entry(path.to_path_buf())
                    .or_default()
                    .push(source.clone());
                pending.push(path.to_path_buf());
            };
            // A mapped file link can be a barrel. Continue the same project
            // walk from its visible source so nested #imports keep the owner.
            if let Some(target) = self
                .plan_links
                .as_ref()
                .filter(|_| overrides.is_some())
                .and_then(|links| links.links.get(&source))
            {
                if known_files.contains(target) {
                    follow(target);
                }
            }
            let Some(targets) = self.import_targets.get(source.as_path()) else {
                continue;
            };
            if let Some(extras) = targets.extras() {
                if !extras.manual_mocks.is_empty() {
                    self.follow_local_manual_mocks(&source, &mut follow);
                }
                for (specifier, load) in &extras.manual_mocks {
                    for mock in project.mapped_manual_mocks(specifier, *load, known_files) {
                        follow(&mock);
                        mappings.push((source.clone(), mock, EdgeKind::Resource, None));
                    }
                }
            }
            for (specifier, records) in &targets.records {
                for record in records.values_by_kind().filter(|r| r.dependency_eligible) {
                    // A covered runtime entry can itself import a conditional module.
                    if let Some(entry) = record
                        .workspace_entry
                        .as_ref()
                        .filter(|_| overrides.is_some())
                    {
                        follow(entry.as_ref());
                    }
                    if let ImportTarget::File(path) = &record.target {
                        follow(path);
                    }
                }
                if let Some(paths) =
                    overrides.and_then(|map| map.get(&(source.as_path(), specifier.as_ref())))
                {
                    for path in paths {
                        follow(path);
                        mappings.push((source.clone(), path.clone(), EdgeKind::Import, None));
                    }
                }
                for mapper in &project.module_name_mapper {
                    if let Some((index, resolved)) = mapper.resolve_visible_mapping(
                        specifier,
                        records
                            .keys_by_kind()
                            .map(|kind| targets.emitted_load(kind)),
                        |candidate| known_files.contains(candidate),
                    ) {
                        // A second file edge would bypass the barrel's symbol selection.
                        if project.runner == crate::codebase::test_discovery::TestRunner::Vitest
                            && matches!(targets.get(specifier), Some(ImportTarget::File(path)) if path.as_ref() == resolved.as_path())
                        {
                            continue;
                        }
                        follow(&resolved);
                        mappings.push((source.clone(), resolved, EdgeKind::Import, Some(index)));
                    }
                }
            }
        }
        self.emit_reachable_mappings(tests, &parents, mappings, edges)
    }
}

include!("vitest_dominance.rs");

include!("vitest_overrides.rs");

impl DepGraph {
    /// Test files whose `@jest-environment` docblock Jest could not run, with
    /// the docblock line. Their resolution keeps every conditional target.
    pub fn jest_docblock_invalid(&self) -> impl Iterator<Item = (&PathBuf, u32)> {
        self.vitest_setup_projects
            .iter()
            .filter_map(|project| project.jest_docblock.as_ref())
            .flat_map(|projection| projection.invalid.iter().map(|(path, line)| (path, *line)))
    }
}
