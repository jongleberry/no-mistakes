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
        if overrides.iter().flatten().any(|sets| {
            !sets.default.is_empty() || sets.docblock.iter().any(|paths| !paths.is_empty())
        }) {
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
            let only_resolver = project.module_name_mapper.len() == 1;
            // A docblock group's tests walk the same imports, but each group
            // emits the targets of its own effective export conditions.
            let mut groups: Vec<(Option<usize>, Vec<PathBuf>)> = vec![(None, Vec::new())];
            for test in &tests {
                let assignment = project
                    .jest_docblock
                    .as_ref()
                    .and_then(|projection| projection.assignments.get(test).copied());
                match assignment {
                    None => groups[0].1.push(test.clone()),
                    Some(index) => {
                        if let Some(group) = groups.iter_mut().find(|(i, _)| *i == Some(index)) {
                            group.1.push(test.clone());
                        } else {
                            groups.push((Some(index), vec![test.clone()]));
                        }
                    }
                }
            }
            for (assignment, group) in groups {
                if group.is_empty() {
                    continue;
                }
                let group_paths = paths.as_ref().map(|sets| match assignment {
                    None => &*sets.default,
                    Some(index) => &*sets.docblock[index],
                });
                if group_paths.is_some_and(|p| p.is_empty()) && only_resolver {
                    continue;
                }
                let emitted = self.emit_mapped_imports(&group, project, &known_files, group_paths, &mut edges);
                emitted_aliases[project_idx].extend(emitted);
            }
        }
        SetupMaterialization { edges, setup_targets, emitted_aliases, known_files }
    }

}

include!("methods_lazy_vitest_setup_emit.rs");
