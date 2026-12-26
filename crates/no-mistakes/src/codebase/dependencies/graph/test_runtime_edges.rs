/// A lazy projection of the canonical index, shared by test rules. Like the
/// Vitest setup overlay it indexes both directions and borrows untouched rows.
struct TestRuntimeEdges {
    overlay: crate::edge_index::SetupEdgeOverlay<NodeId, EdgeKind>,
    entries_by_source: FxHashMap<PathBuf, Vec<FileNode>>,
}

impl DepGraph {
    fn test_runtime_overlay(&self) -> &TestRuntimeEdges {
        self.test_runtime.get_or_init(|| {
            // The rules supply their setup roots and follow only load edges.
            let mut edges = Vec::new();
            let mut entries_by_source: FxHashMap<PathBuf, Vec<FileNode>> = fx_map();
            for (path, file) in &self.import_targets {
                for record in file.records.values().flat_map(|spec| spec.by_kind.values()) {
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
            TestRuntimeEdges {
                overlay: crate::edge_index::SetupEdgeOverlay::from_setup_edges(
                    &self.edges,
                    edges,
                    |(node, kind)| adjacency_sort_key(node, *kind),
                ),
                entries_by_source,
            }
        })
    }

    pub(crate) fn test_runtime_edges(
        &self,
    ) -> crate::edge_index::TraversalEdges<'_, NodeId, EdgeKind> {
        crate::edge_index::TraversalEdges::new(
            &self.edges,
            Some(&self.test_runtime_overlay().overlay),
        )
    }

    pub(crate) fn test_runtime_deps(
        &self,
        roots: &[NodeId],
        allowed: &HashSet<EdgeKind>,
        file_universe: Option<&crate::fx::PathSet>,
        excluded: Option<&HashSet<PathBuf>>,
    ) -> Vec<NodeEntry> {
        // A mock of the mapped source replaces the package body as well.
        let aliases = &self.test_runtime_overlay().entries_by_source;
        let expanded = excluded
            .filter(|cuts| cuts.iter().any(|p| aliases.contains_key(p)))
            .map(|cuts| {
                let mut files = cuts.clone();
                for path in cuts {
                    if let Some(entries) = aliases.get(path) {
                        files.extend(entries.iter().map(|entry| entry.to_path_buf()));
                    }
                }
                files
            });
        bfs_with_file_universe(
            &normalize_nodes(roots),
            self.test_runtime_edges(),
            None,
            Some(allowed),
            file_universe,
            expanded.as_ref().or(excluded),
        )
    }
}
