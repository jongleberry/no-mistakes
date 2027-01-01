/// A lazy projection of the canonical index, shared by test rules. Like the
/// Vitest setup overlay it indexes both directions and borrows untouched rows.
#[doc(hidden)]
pub struct TestRuntimeEdges {
    pub uncertain: FxHashSet<PathBuf>,
    pub uncertain_helpers: FxHashSet<PathBuf>,
    // Importer and spelling identify the loaded export even when paths converge.
    call_entries: FxHashMap<PathBuf, FxHashMap<String, FileNode>>,
    // Direct import() checks start at the loaded entry. A missing value records
    // a shadowed load whose alias policy could not be determined.
    dynamic: FxHashMap<PathBuf, FxHashMap<String, Option<FileNode>>>,
    overlay: crate::edge_index::SetupEdgeOverlay<NodeId, EdgeKind>,
    entries_by_source: FxHashMap<PathBuf, Vec<(String, FileNode)>>,
}

impl DepGraph {
    // Group test roots by the same full-mock cuts used by the import walk.
    #[doc(hidden)]
    pub fn mocked_runtime_entries(
        &self,
        file: &Path,
        runtime: &TestRuntimeEdges,
    ) -> Vec<PathBuf> {
        let mut entries = Vec::new();
        if let Some(boundaries) = self.root_mock_boundaries.get(file) {
            for (target, name) in &boundaries.specifiers {
                if boundaries.blocked.contains(target) {
                    entries.extend(runtime.entries_for(target, name).map(Path::to_owned));
                }
            }
            entries.sort();
            entries.dedup();
        }
        entries
    }

    #[doc(hidden)]
    pub fn test_runtime_overlay(&self) -> &TestRuntimeEdges {
        self.test_runtime
            .get_or_init(|| self.project_test_runtime(|_, _, _| Some(true)))
    }

    #[doc(hidden)]
    pub fn project_test_runtime(
        &self,
        load: impl Fn(&str, &Path, EdgeKind) -> Option<bool>,
    ) -> TestRuntimeEdges {
        let mut uncertain = fx_set();
        let mut uncertain_helpers = fx_set();
        let mut call_entries: FxHashMap<PathBuf, FxHashMap<String, FileNode>> = fx_map();
        let mut dynamic: FxHashMap<PathBuf, FxHashMap<String, Option<FileNode>>> = fx_map();
        // The rules supply their setup roots and follow only load edges.
        let mut edges = Vec::new();
        let mut entries_by_source: FxHashMap<PathBuf, Vec<(String, FileNode)>> = fx_map();
        for (path, file) in &self.import_targets {
            for (specifier, spec) in &file.records {
                for record in spec.values_by_kind() {
                    let Some(entry) = &record.workspace_entry else {
                        continue;
                    };
                    let mapped = match &record.target {
                        ImportTarget::File(mapped) => mapped.to_path_buf(),
                        _ => entry.as_ref().to_path_buf(),
                    };
                    for kind in [
                        EdgeKind::Import,
                        EdgeKind::Require,
                        EdgeKind::DynamicImport,
                        EdgeKind::ConditionalRequire,
                        EdgeKind::ConditionalDynamicImport,
                    ] {
                        if record.graph_edges & import_edge_bit(kind) == 0 {
                            continue;
                        }
                        // A package's declaration and runtime files differ even
                        // without a paths alias. Keep the ordinary package load
                        // unless a known runner mapping redirects it.
                        let decision = load(specifier, entry, kind).or_else(|| {
                            (record.runtime_preference == RuntimePreference::Package).then_some(true)
                        });
                        if matches!(
                            kind,
                            EdgeKind::DynamicImport | EdgeKind::ConditionalDynamicImport
                        ) && decision != Some(false)
                        {
                            dynamic
                                .entry(path.to_path_buf())
                                .or_default()
                                .insert(specifier.to_string(), decision.map(|_| entry.clone()));
                        }
                        match decision {
                            Some(true) => {}
                            Some(false) => continue,
                            None => {
                                uncertain.insert(path.to_path_buf());
                                if matches!(kind, EdgeKind::Import | EdgeKind::Require) {
                                    uncertain_helpers.insert(path.to_path_buf());
                                }
                                continue;
                            }
                        }
                        if kind == EdgeKind::Import {
                            call_entries
                                .entry(path.to_path_buf())
                                .or_default()
                                .insert(specifier.to_string(), entry.clone());
                        }
                        edges.push(CanonicalEdge::new(
                            NodeId::file(path.as_ref()),
                            NodeId::File(entry.clone()),
                            kind,
                        ));
                        entries_by_source
                            .entry(mapped.clone())
                            .or_default()
                            .push((specifier.to_string(), entry.clone()));
                    }
                }
            }
        }
        TestRuntimeEdges {
            uncertain,
            uncertain_helpers,
            dynamic,
            call_entries,
            overlay: crate::edge_index::SetupEdgeOverlay::from_setup_edges(
                &self.edges,
                edges,
                |(node, kind)| adjacency_sort_key(node, *kind),
            ),
            entries_by_source,
        }
    }

    #[doc(hidden)]
    pub fn test_runtime_edges<'a>(
        &'a self,
        projection: Option<&'a TestRuntimeEdges>,
    ) -> crate::edge_index::TraversalEdges<'a, NodeId, EdgeKind> {
        crate::edge_index::TraversalEdges::new(
            &self.edges,
            Some(
                &projection
                    .unwrap_or_else(|| self.test_runtime_overlay())
                    .overlay,
            ),
        )
    }

    #[doc(hidden)]
    pub fn test_runtime_deps(
        &self,
        projection: Option<&TestRuntimeEdges>,
        roots: &[NodeId],
        allowed: &HashSet<EdgeKind>,
        file_universe: Option<&crate::fx::PathSet>,
        excluded: Option<&HashSet<PathBuf>>,
    ) -> Vec<NodeEntry> {
        bfs_with_file_universe(
            &normalize_nodes(roots),
            self.test_runtime_edges(projection),
            None,
            Some(allowed),
            file_universe,
            excluded,
            None,
        )
    }
}

impl TestRuntimeEdges {
    #[doc(hidden)]
    pub fn dynamic_entry(&self, file: &Path, name: &str) -> Option<&Option<FileNode>> {
        self.dynamic.get(file)?.get(name)
    }

    // Two load specifiers can share a TypeScript target but execute different files.
    #[doc(hidden)]
    pub fn entries_for<'a>(
        &'a self,
        source: &Path,
        specifier: &'a str,
    ) -> impl Iterator<Item = &'a Path> {
        self.entries_by_source
            .get(source)
            .into_iter()
            .flatten()
            .filter(move |(name, _)| name == specifier)
            .map(|(_, entry)| entry.as_ref())
    }
}

include!("test_runtime_calls.rs");
include!("test_runtime_members.rs");
