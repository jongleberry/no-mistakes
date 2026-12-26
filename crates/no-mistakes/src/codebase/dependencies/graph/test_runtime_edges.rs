/// A lazy projection of the canonical index, shared by test rules. Like the
/// Vitest setup overlay it indexes both directions and borrows untouched rows.
pub(crate) struct TestRuntimeEdges {
    pub(crate) uncertain: FxHashSet<PathBuf>,
    overlay: crate::edge_index::SetupEdgeOverlay<NodeId, EdgeKind>,
    entries_by_source: FxHashMap<PathBuf, Vec<FileNode>>,
}

impl DepGraph {
    pub(crate) fn test_runtime_overlay(&self) -> &TestRuntimeEdges {
        self.test_runtime
            .get_or_init(|| self.project_test_runtime(|_, _, _| Some(true)))
    }

    pub(crate) fn project_test_runtime(
        &self,
        load: impl Fn(&str, &Path, EdgeKind) -> Option<bool>,
    ) -> TestRuntimeEdges {
        let mut uncertain = fx_set();
        // The rules supply their setup roots and follow only load edges.
        let mut edges = Vec::new();
        let mut entries_by_source: FxHashMap<PathBuf, Vec<FileNode>> = fx_map();
        for (path, file) in &self.import_targets {
            for (specifier, spec) in &file.records {
                for record in spec.by_kind.values() {
                    let (Some(entry), ImportTarget::File(mapped)) =
                        (&record.workspace_entry, &record.target)
                    else {
                        continue;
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
                        match load(specifier, entry, kind) {
                            Some(true) => {}
                            Some(false) => continue,
                            None => {
                                uncertain.insert(path.clone());
                                continue;
                            }
                        }
                        edges.push(CanonicalEdge::new(
                            NodeId::file(path),
                            NodeId::File(entry.clone()),
                            kind,
                        ));
                        entries_by_source
                            .entry(mapped.clone())
                            .or_default()
                            .push(entry.clone());
                    }
                }
            }
        }
        TestRuntimeEdges {
            uncertain,
            overlay: crate::edge_index::SetupEdgeOverlay::from_setup_edges(
                &self.edges,
                edges,
                |(node, kind)| adjacency_sort_key(node, *kind),
            ),
            entries_by_source,
        }
    }

    pub(crate) fn test_runtime_edges<'a>(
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

    pub(crate) fn test_runtime_deps(
        &self,
        projection: Option<&TestRuntimeEdges>,
        roots: &[NodeId],
        allowed: &HashSet<EdgeKind>,
        file_universe: Option<&crate::fx::PathSet>,
        excluded: Option<&HashSet<PathBuf>>,
    ) -> Vec<NodeEntry> {
        // A mock of the mapped source replaces the package body as well.
        let aliases = &projection
            .unwrap_or_else(|| self.test_runtime_overlay())
            .entries_by_source;
        let expanded = excluded.and_then(|cuts| Self::expanded_cuts(aliases, cuts));
        bfs_with_file_universe(
            &normalize_nodes(roots),
            self.test_runtime_edges(projection),
            None,
            Some(allowed),
            file_universe,
            expanded.as_ref().or(excluded),
        )
    }

    fn expanded_cuts(
        aliases: &FxHashMap<PathBuf, Vec<FileNode>>,
        cuts: &HashSet<PathBuf>,
    ) -> Option<HashSet<PathBuf>> {
        if !cuts.iter().any(|path| aliases.contains_key(path)) {
            return None;
        }
        let mut files = cuts.clone();
        for path in cuts {
            if let Some(entries) = aliases.get(path) {
                files.extend(entries.iter().map(|entry| entry.to_path_buf()));
            }
        }
        Some(files)
    }
}

impl TestRuntimeEdges {
    pub(crate) fn expand(&self, paths: &HashSet<PathBuf>) -> Option<HashSet<PathBuf>> {
        DepGraph::expanded_cuts(&self.entries_by_source, paths)
    }
}
