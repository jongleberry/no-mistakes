impl DepGraph {
    /// Attach compact Vitest ownership relationships to an already-built
    /// canonical graph. Expansion is deferred until adjacency is requested.
    pub fn with_vitest_setup_projects(mut self, projects: Vec<VitestSetupProject>) -> Self {
        self.vitest_setup_projects = projects;
        self.selector_import_sites.vitest_initialization.broad_readers.take();
        self.playwright_owners = OnceLock::new();
        self.effective_edges = OnceLock::new();
        self
    }

    fn materialize_vitest_setup_edges(&self, previous: Option<&std::collections::BTreeSet<PathBuf>>) -> Vec<CanonicalEdge<NodeId, EdgeKind>> {
        self.materialize_vitest_setup_with_provenance(previous).edges
    }

    fn materialize_vitest_setup_with_provenance(&self, previous: Option<&std::collections::BTreeSet<PathBuf>>) -> SetupMaterialization {
        let mut edges = Vec::new();
        let mut setup_targets = vec![FxHashSet::default(); self.vitest_setup_projects.len()];
        let mut emitted_aliases = vec![FxHashSet::default(); self.vitest_setup_projects.len()];

        let mut known_files = crate::fx::PathSet::default();
        let mut tests = self
            .edges
            .forward_keys()
            .filter_map(|node| match node {
                NodeId::File(path) => {
                    known_files.insert(path.to_path_buf());
                    Some(path.to_path_buf())
                }
                _ => None,
            })
            .collect::<std::collections::BTreeSet<_>>();
        known_files.extend(self.import_targets.keys().map(|path| path.to_path_buf()));
        if self.vitest_setup_projects.iter().any(|p| !p.module_name_mapper.is_empty()) {
            known_files.extend(self.visible_files.iter().cloned());
        }
        known_files.extend(previous.into_iter().flatten().cloned());
        let overrides = self.vitest_overrides(&known_files);
        if overrides.iter().flatten().any(|paths| !paths.is_empty()) {
            tests.extend(self.import_targets.keys().map(|path| path.to_path_buf()));
        }
        let candidates = setup_owner_candidates(&self.vitest_setup_projects, &overrides);
        if candidates.is_empty() {
            return SetupMaterialization { edges, setup_targets, emitted_aliases, known_files };
        }
        tests.extend(self.vitest_setup_projects.iter().flat_map(|project| project.tests.iter().cloned()));
        let mut owners = vec![Vec::new(); self.vitest_setup_projects.len()];
        for test in tests {
            let relative = crate::codebase::ts_source::relative_slash_path(&self.root, &test);
            let matched = candidates
                .iter()
                .copied()
                .filter(|(_, project)| project.owns_setup(&relative, &test))
                .collect::<Vec<_>>();
            let matched_refs = matched.iter().map(|(_, p)| *p).collect::<Vec<_>>();
            for (project_idx, project) in matched.iter().copied() {
                // A nested config does not cancel a parent's explicit dependencies.
                if project.playwright_setup.is_some() {
                    owners[project_idx].push(test.clone());
                }
                if !project.any_folder_tests.contains(&test) && vitest_project_is_dominated(project, &matched_refs) {
                    continue;
                }
                for state in project.storage_state.iter().flatten().filter(|s| s.certain && !s.projected_by_target) {
                    edges.push(CanonicalEdge::new(NodeId::file(&test), NodeId::file(&state.file), EdgeKind::Resource));
                }
                let setup_rel = project.linked_tests.get(&test).map_or(relative.as_str(), |(a, _)| a.as_str());
                edges.extend(project.setups_for(setup_rel).map(|(setup, field)| {
                    setup_targets[project_idx].insert(crate::codebase::ts_resolver::normalize_path(setup));
                    CanonicalEdge::new(
                        NodeId::file(test.clone()),
                        NodeId::file(setup.clone()),
                        if project.runner == crate::codebase::test_discovery::TestRunner::Playwright {
                            EdgeKind::Resource
                        } else {
                            EdgeKind::VitestSetup(*field)
                        },
                    )
                }));
                if !project.module_name_mapper.is_empty() {
                    owners[project_idx].push(test.clone());
                }
            }
        }
        self.append_playwright_setup_edges(&owners, &mut edges);
        self.append_linked_discovery_edges(&mut edges);
        for (project_idx, ((project, tests), paths)) in self.vitest_setup_projects.iter().zip(owners).zip(overrides).enumerate() {
            if tests.is_empty() || project.module_name_mapper.is_empty() { continue; }
            let paths = paths.as_deref();
            if paths.is_some_and(|p| p.is_empty()) && project.module_name_mapper.len() == 1 {
                continue;
            }
            emitted_aliases[project_idx] = self.emit_mapped_imports(&tests, project, &known_files, paths, &mut edges);
        }
        SetupMaterialization { edges, setup_targets, emitted_aliases, known_files }
    }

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
            if let Some(target) = self.plan_links.as_ref().filter(|_| overrides.is_some()).and_then(|links| links.links.get(&source)) {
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
                    if let Some(entry) = record.workspace_entry.as_ref().filter(|_| overrides.is_some()) {
                        follow(entry.as_ref());
                    }
                    if let ImportTarget::File(path) = &record.target {
                        follow(path);
                    }
                }
                if let Some(paths) = overrides.and_then(|map| map.get(&(source.as_path(), specifier.as_ref()))) {
                    for path in paths {
                        follow(path);
                        mappings.push((source.clone(), path.clone(), EdgeKind::Import, None));
                    }
                }
                for mapper in &project.module_name_mapper {
                    if let Some((index, resolved)) = mapper.resolve_visible_mapping(
                        specifier,
                        records.keys_by_kind().map(|kind| targets.emitted_load(kind)),
                        |candidate| known_files.contains(candidate),
                    ) {
                        // A second file edge would bypass the barrel's symbol selection.
                        if project.runner == crate::codebase::test_discovery::TestRunner::Vitest
                            && matches!(targets.get(specifier), Some(ImportTarget::File(path)) if path.as_ref() == resolved.as_path()) {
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
