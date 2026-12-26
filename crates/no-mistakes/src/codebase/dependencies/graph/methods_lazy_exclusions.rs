impl DepGraph {
    /// Follow reverse edges while treating excluded files as traversal barriers.
    pub(crate) fn dependents_of_excluding_files(
        &self,
        roots: &[NodeId],
        max_depth: Option<usize>,
        allowed: Option<&HashSet<EdgeKind>>,
        excluded: &HashSet<PathBuf>,
    ) -> Vec<NodeEntry> {
        let roots = normalize_nodes(roots);
        bfs_excluding_files(
            &roots,
            self.traversal_edges().reverse_view(),
            max_depth,
            allowed,
            excluded,
        )
    }

    /// Reverse symbol traversal with excluded owner/importer files pruned in BFS.
    pub(crate) fn dependents_of_symbol_nodes_excluding_files(
        &self,
        roots: &[NodeId],
        max_depth: Option<usize>,
        allowed: Option<&HashSet<EdgeKind>>,
        excluded: &HashSet<PathBuf>,
    ) -> Vec<NodeEntry> {
        let roots = normalize_nodes(roots);
        bfs_skipping_symbol_owner_files_excluding_files(
            &roots,
            self.traversal_edges().reverse_view(),
            max_depth,
            allowed,
            excluded,
        )
    }

    pub(crate) fn deps_of_excluding_files(
        &self,
        roots: &[NodeId],
        allowed: Option<&HashSet<EdgeKind>>,
        excluded: &HashSet<PathBuf>,
    ) -> Vec<NodeEntry> {
        let roots = normalize_nodes(roots);
        bfs_excluding_files(
            &roots,
            self.traversal_edges(),
            None,
            allowed,
            excluded,
        )
    }

    /// Include runner-visible package entries only for tests. Ordinary checks
    /// sharing this graph still see just the mapped source.
    pub(crate) fn test_runtime_deps(
        &self,
        roots: &[NodeId],
        allowed: &HashSet<EdgeKind>,
        file_universe: Option<&crate::fx::PathSet>,
        excluded: Option<&HashSet<PathBuf>>,
    ) -> Vec<NodeEntry> {
        bfs_with_file_universe(
            &normalize_nodes(roots),
            self.traversal_edges(),
            None,
            Some(allowed),
            file_universe,
            excluded,
            Some(&self.import_targets),
        )
    }
}

// Read the per-operation classifications recorded by the graph builder.
// A mock of the mapped file also cuts the package load for that specifier.
fn shadowed_workspace_loads<'a, 'b>(
    targets: &'a ImportTargetMap,
    node: &NodeId,
    allowed: Option<&'b HashSet<EdgeKind>>,
    excluded: Option<&'b HashSet<PathBuf>>,
) -> impl Iterator<Item = (&'a NodeId, &'a EdgeKind)> + 'b
where
    'a: 'b,
{
    let records = match node {
        NodeId::File(file) => targets.get(file.as_ref()),
        _ => None,
    };
    records.into_iter()
        .flat_map(|file| file.records.values())
        .flat_map(|specifier| specifier.by_kind.values())
        .filter_map(move |record| {
            let entry = record.workspace_entry.as_deref()?;
            let ImportTarget::File(mapped) = &record.target else { return None };
            if excluded.is_some_and(|cuts| cuts.contains(mapped)) {
                return None;
            }
            let loads = [EdgeKind::Import, EdgeKind::Require, EdgeKind::DynamicImport,
                EdgeKind::ConditionalRequire, EdgeKind::ConditionalDynamicImport];
            loads.iter().any(|kind| {
                record.graph_edges & import_edge_bit(*kind) != 0
                    && allowed.is_none_or(|kinds| kinds.contains(kind))
            }).then_some((entry, &EdgeKind::WorkspaceImport))
        })
}
