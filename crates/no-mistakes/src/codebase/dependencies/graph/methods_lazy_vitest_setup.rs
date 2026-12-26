impl DepGraph {
    /// Attach compact Vitest ownership relationships to an already-built
    /// canonical graph. Expansion is deferred until adjacency is requested.
    pub(crate) fn with_vitest_setup_projects(mut self, projects: Vec<VitestSetupProject>) -> Self {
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
        if let Some(previous) = previous {
            known_files.extend(previous.iter().cloned());
        }
        tests.extend(
            self.vitest_setup_projects
                .iter()
                .flat_map(|project| project.tests.iter().cloned()),
        );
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
                edges.extend(project.setups.iter().map(|(setup, field)| {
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
        for (project, tests) in self.vitest_setup_projects.iter().zip(owners) {
            if tests.is_empty() || project.module_name_mapper.is_empty() {
                continue;
            }
            if let Ok(mapper) = crate::integration_tests::test_config::jest::mapper::compile_mapper(
                &project.module_name_mapper,
            ) {
                self.emit_mapped_imports(&tests, project, &mapper, &known_files, &mut edges);
            }
        }
        edges
    }

    fn emit_mapped_imports(
        &self,
        tests: &[PathBuf],
        project: &VitestSetupProject,
        mapper: &[crate::integration_tests::test_config::jest::mapper::CompiledModuleNameMapping],
        known_files: &crate::fx::PathSet,
        edges: &mut Vec<CanonicalEdge<NodeId, EdgeKind>>,
    ) {
        use crate::integration_tests::test_config::jest::mapper::{
            apply_compiled_mapper, resolve_path_with_extensions,
        };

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
            let mut follow = |path: &PathBuf| {
                parents
                    .entry(path.clone())
                    .or_default()
                    .push(source.clone());
                pending.push(path.clone());
            };
            let Some(targets) = self.import_targets.get(&source) else {
                continue;
            };
            for (specifier, records) in &targets.records {
                for record in records.by_kind.values().filter(|r| r.dependency_eligible) {
                    if let ImportTarget::File(path) = &record.target {
                        follow(path);
                    }
                }
                for mapped in apply_compiled_mapper(mapper, specifier) {
                    if let Some(resolved) =
                        resolve_path_with_extensions(Path::new(&mapped), |candidate| {
                            known_files.contains(candidate)
                        })
                    {
                        follow(&resolved);
                        mappings.push((source.clone(), resolved));
                        break;
                    }
                }
            }
        }
        let mut reachable: FxHashMap<PathBuf, crate::fx::PathSet> = fx_map();
        while let Some((source, target)) = mappings.pop() {
            if reachable
                .entry(source.clone())
                .or_default()
                .insert(target.clone())
            {
                mappings.extend(
                    parents
                        .get(&source)
                        .into_iter()
                        .flatten()
                        .map(|parent| (parent.clone(), target.clone())),
                );
            }
        }
        for test in tests {
            for target in reachable.remove(test).into_iter().flatten() {
                edges.push(CanonicalEdge::new(
                    NodeId::file(test),
                    NodeId::file(target),
                    EdgeKind::Import,
                ));
            }
        }
    }
}

fn vitest_project_is_dominated(
    project: &VitestSetupProject,
    matched: &[&VitestSetupProject],
) -> bool {
    let Some(scope) = project.scope.as_deref() else {
        return false;
    };
    matched.iter().any(|other| {
        other.runner == project.runner
            && other.config != project.config
            && other
                .scope
                .as_deref()
                .is_some_and(|other_scope| vitest_scope_is_descendant(scope, other_scope))
    })
}

fn vitest_scope_is_descendant(ancestor: &str, descendant: &str) -> bool {
    let ancestor = if ancestor == "." { "" } else { ancestor };
    let descendant = if descendant == "." { "" } else { descendant };
    ancestor != descendant
        && if ancestor.is_empty() {
            !descendant.is_empty()
        } else {
            descendant
                .strip_prefix(ancestor)
                .is_some_and(|rest| rest.starts_with('/'))
        }
}
