type SuppressedImportEdges = crate::fx::FxHashSet<(PathBuf, PathBuf)>;

impl DepGraph {
    /// Attach compact Vitest ownership relationships to an already-built
    /// canonical graph. Expansion is deferred until adjacency is requested.
    pub(crate) fn with_vitest_setup_projects(mut self, projects: Vec<VitestSetupProject>) -> Self {
        self.vitest_setup_projects = projects;
        self.effective_edges = OnceLock::new();
        self
    }

    fn build_effective_edges(&self) -> EdgeIndex<NodeId, EdgeKind> {
        let (vitest_edges, suppressed) =
            self.materialize_vitest_setup_edges_with_suppressions(None);
        let nodes = self
            .edges
            .forward()
            .keys()
            .cloned()
            .chain(
                vitest_edges
                    .iter()
                    .flat_map(|edge| [edge.from.clone(), edge.to.clone()]),
            )
            .collect::<Vec<_>>();
        let edges = self
            .edges
            .edges()
            .iter()
            .filter(|edge| !is_suppressed_mapped_edge(edge, &suppressed))
            .cloned()
            .chain(vitest_edges);
        let mut index = EdgeIndex::from_edges_and_nodes(edges, nodes);
        sort_edge_index_adjacency(&mut index);
        index
    }

    fn materialize_vitest_setup_edges(
        &self,
        previous: Option<&std::collections::BTreeSet<PathBuf>>,
    ) -> Vec<CanonicalEdge<NodeId, EdgeKind>> {
        self.materialize_vitest_setup_edges_with_suppressions(previous)
            .0
    }

    fn materialize_vitest_setup_edges_with_suppressions(
        &self,
        previous: Option<&std::collections::BTreeSet<PathBuf>>,
    ) -> (Vec<CanonicalEdge<NodeId, EdgeKind>>, SuppressedImportEdges) {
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
                owners[project_idx].push(test.clone());
            }
        }
        let mut project_replaced =
            vec![crate::fx::FxHashSet::default(); self.vitest_setup_projects.len()];
        let mut any_mapper = false;
        for (idx, (project, tests)) in self.vitest_setup_projects.iter().zip(&owners).enumerate() {
            if tests.is_empty() || project.module_name_mapper.is_empty() {
                continue;
            }
            if let Ok(mapper) = crate::integration_tests::test_config::jest::mapper::compile_mapper(
                &project.module_name_mapper,
            ) {
                any_mapper = true;
                project_replaced[idx] =
                    self.emit_mapped_imports(tests, project, &mapper, &known_files, &mut edges);
            }
        }
        let suppressed = if any_mapper && previous.is_none() {
            self.collect_suppressed_mapped_edges(&owners, &project_replaced, &mut edges)
        } else {
            crate::fx::FxHashSet::default()
        };
        (edges, suppressed)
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

fn resolve_mapped_target(
    mapper: &[crate::integration_tests::test_config::jest::mapper::CompiledModuleNameMapping],
    specifier: &str,
    known_files: &crate::fx::PathSet,
) -> Option<PathBuf> {
    use crate::integration_tests::test_config::jest::mapper::{
        apply_compiled_mapper, resolve_path_with_extensions,
    };
    apply_compiled_mapper(mapper, specifier)
        .into_iter()
        .find_map(|mapped| {
            resolve_path_with_extensions(Path::new(&mapped), |candidate| {
                known_files.contains(candidate)
            })
        })
}

fn is_suppressed_mapped_edge(
    edge: &CanonicalEdge<NodeId, EdgeKind>,
    suppressed: &SuppressedImportEdges,
) -> bool {
    if suppressed.is_empty()
        || !matches!(
            edge.kind,
            EdgeKind::Import
                | EdgeKind::TypeImport
                | EdgeKind::DynamicImport
                | EdgeKind::Require
                | EdgeKind::WorkspaceImport
                | EdgeKind::AssetImport
        )
    {
        return false;
    }
    let (Some(from), Some(to)) = (edge.from.as_file(), edge.to.as_file()) else {
        return false;
    };
    from != to && suppressed.contains(&(from.to_path_buf(), to.to_path_buf()))
}
