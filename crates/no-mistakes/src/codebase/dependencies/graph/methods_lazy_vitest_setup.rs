impl DepGraph {
    /// Attach compact Vitest ownership relationships to an already-built
    /// canonical graph. Expansion is deferred until adjacency is requested.
    pub(crate) fn with_vitest_setup_projects(
        mut self,
        projects: Vec<VitestSetupProject>,
    ) -> Self {
        self.vitest_setup_projects = projects;
        self.effective_edges = OnceLock::new();
        self
    }

    fn materialize_vitest_setup_edges(&self) -> Vec<CanonicalEdge<NodeId, EdgeKind>> {
        let mut edges = Vec::new();
        let mut known_files = crate::fx::PathSet::default();
        let mut tests = self
            .edges
            .forward()
            .keys()
            .filter_map(|node| match node {
                NodeId::File(path) => {
                    known_files.insert(path.to_path_buf());
                    Some(path.to_path_buf())
                }
                _ => None,
            })
            .collect::<std::collections::BTreeSet<_>>();
        for path in self.import_targets.keys() {
            known_files.insert(path.clone());
        }
        tests.extend(
            self.vitest_setup_projects
                .iter()
                .flat_map(|project| project.tests.iter().cloned()),
        );
        let compiled_mappers = self
            .vitest_setup_projects
            .iter()
            .map(|project| {
                (!project.module_name_mapper.is_empty())
                    .then(|| {
                        crate::integration_tests::test_config::jest::mapper::compile_mapper(
                            &project.module_name_mapper,
                        )
                        .ok()
                    })
                    .flatten()
            })
            .collect::<Vec<_>>();
        let mut mapped_setups_seen = std::collections::BTreeSet::new();
        for test in tests {
            let relative = crate::codebase::ts_source::relative_slash_path(&self.root, &test);
            let matched = self
                .vitest_setup_projects
                .iter()
                .enumerate()
                .filter(|(_, project)| project.filter.is_match(&relative))
                .collect::<Vec<_>>();
            let matched_refs = matched.iter().map(|(_, p)| *p).collect::<Vec<_>>();
            for (project_idx, project) in matched
                .iter()
                .copied()
                .filter(|(_, project)| !vitest_project_is_dominated(project, &matched_refs))
            {
                edges.extend(project.setups.iter().map(|(setup, field)| {
                    CanonicalEdge::new(
                        NodeId::file(test.clone()),
                        NodeId::file(setup.clone()),
                        EdgeKind::VitestSetup(*field),
                    )
                }));
                if let Some(mapper) = compiled_mappers[project_idx].as_deref() {
                    self.emit_mapped_imports(&test, mapper, &known_files, &mut edges);
                    for (setup, _) in &project.setups {
                        if mapped_setups_seen.insert((project_idx, setup.clone())) {
                            self.emit_mapped_imports(setup, mapper, &known_files, &mut edges);
                        }
                    }
                }
            }
        }
        edges
    }

    fn emit_mapped_imports(
        &self,
        source: &Path,
        mapper: &[crate::integration_tests::test_config::jest::mapper::CompiledModuleNameMapping],
        known_files: &crate::fx::PathSet,
        edges: &mut Vec<CanonicalEdge<NodeId, EdgeKind>>,
    ) {
        let Some(targets) = self.import_targets.get(source) else {
            return;
        };
        for specifier in targets.records.keys() {
            for mapped in
                crate::integration_tests::test_config::jest::mapper::apply_compiled_mapper(
                    mapper, specifier,
                )
            {
                if let Some(resolved) =
                    crate::integration_tests::test_config::jest::mapper::resolve_path_with_extensions(
                        Path::new(&mapped),
                        |candidate| known_files.contains(candidate),
                    )
                {
                    edges.push(CanonicalEdge::new(
                        NodeId::file(source),
                        NodeId::file(resolved),
                        EdgeKind::Import,
                    ));
                    break;
                }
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
