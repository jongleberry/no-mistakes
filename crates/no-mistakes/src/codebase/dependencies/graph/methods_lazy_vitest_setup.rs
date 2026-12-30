impl DepGraph {
    /// Attach compact Vitest ownership relationships to an already-built
    /// canonical graph. Expansion is deferred until adjacency is requested.
    pub fn with_vitest_setup_projects(mut self, projects: Vec<VitestSetupProject>) -> Self {
        self.vitest_setup_projects = projects;
        self.playwright_owners = OnceLock::new();
        self.effective_edges = OnceLock::new();
        self
    }

    fn materialize_vitest_setup_edges(&self, previous: Option<&std::collections::BTreeSet<PathBuf>>) -> Vec<CanonicalEdge<NodeId, EdgeKind>> {
        let mut edges = Vec::new();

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
        known_files.extend(self.import_targets.keys().cloned());
        if self.vitest_setup_projects.iter().any(|p| !p.module_name_mapper.is_empty()) {
            known_files.extend(self.visible_files.iter().cloned());
        }
        known_files.extend(previous.into_iter().flatten().cloned());
        let overrides = self.vitest_overrides(&known_files);
        if overrides.iter().flatten().any(|paths| !paths.is_empty()) {
            tests.extend(self.import_targets.keys().cloned());
        } else if self.vitest_setup_projects.iter().zip(&overrides).all(|(p, paths)| {
            paths.is_some() && p.setups.is_empty() && p.linked_tests.is_empty()
                && p.module_name_mapper.len() == 1
        }) {
            return edges;
        }
        tests.extend(self.vitest_setup_projects.iter().flat_map(|project| project.tests.iter().cloned()));
        let mut owners = vec![Vec::new(); self.vitest_setup_projects.len()];
        for test in tests {
            let relative = crate::codebase::ts_source::relative_slash_path(&self.root, &test);
            let matched = self
                .vitest_setup_projects
                .iter()
                .enumerate()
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
        for ((project, tests), paths) in self.vitest_setup_projects.iter().zip(owners).zip(overrides) {
            if tests.is_empty() || project.module_name_mapper.is_empty() { continue; }
            let paths = paths.as_deref();
            if paths.is_some_and(|p| p.is_empty()) && project.module_name_mapper.len() == 1 {
                continue;
            }
            self.emit_mapped_imports(&tests, project, &known_files, paths, &mut edges);
        }
        edges
    }

    fn emit_mapped_imports(
        &self,
        tests: &[PathBuf],
        project: &VitestSetupProject,
        known_files: &crate::fx::PathSet,
        overrides: Option<&VitestOverrides<'_>>,
        edges: &mut Vec<CanonicalEdge<NodeId, EdgeKind>>,
    ) {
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
            let Some(targets) = self.import_targets.get(&source) else {
                continue;
            };
            if !targets.manual_mocks.is_empty() {
                self.follow_local_manual_mocks(&source, &mut follow);
            }
            for (specifier, load) in &targets.manual_mocks {
                for mock in project.mapped_manual_mocks(specifier, *load, known_files)
                {
                    follow(&mock);
                    mappings.push((source.clone(), mock, EdgeKind::Resource));
                }
            }
            for (specifier, records) in &targets.records {
                for record in records.by_kind.values().filter(|r| r.dependency_eligible) {
                    // A covered runtime entry can itself import a conditional module.
                    if let Some(entry) = record.workspace_entry.as_ref().filter(|_| overrides.is_some()) {
                        follow(entry.as_ref());
                    }
                    if let ImportTarget::File(path) = &record.target {
                        follow(path);
                    }
                }
                if let Some(paths) = overrides.and_then(|map| map.get(&(source.as_path(), specifier.as_str()))) {
                    for path in paths {
                        follow(path);
                        mappings.push((source.clone(), path.clone(), EdgeKind::Import));
                    }
                }
                for mapper in &project.module_name_mapper {
                    if let Some(resolved) = mapper.resolve_visible(
                        specifier,
                        records.by_kind.keys().map(|kind| targets.emitted_load(kind)),
                        |candidate| known_files.contains(candidate),
                    ) {
                        follow(&resolved);
                        mappings.push((source.clone(), resolved, EdgeKind::Import));
                    }
                }
            }
        }
        let mut reachable: FxHashMap<PathBuf, FxHashSet<(PathBuf, EdgeKind)>> = fx_map();
        while let Some((source, target, kind)) = mappings.pop() {
            if reachable
                .entry(source.clone())
                .or_default()
                .insert((target.clone(), kind))
            {
                mappings.extend(
                    parents
                        .get(&source)
                        .into_iter()
                        .flatten()
                        .map(|parent| (parent.clone(), target.clone(), kind)),
                );
            }
        }
        for test in tests {
            for (target, kind) in reachable.remove(test).into_iter().flatten() {
                if self.include_mapped_imports || kind == EdgeKind::Resource {
                    edges.push(CanonicalEdge::new(NodeId::file(test), NodeId::file(target), kind));
                }
            }
        }
    }
}

include!("vitest_dominance.rs");

include!("vitest_overrides.rs");
