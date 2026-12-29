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
            &BTreeSet::new(),
        )
    }

    /// A shared symbol node can publish an imported type and a different
    /// local function. Do not traverse runtime callers of that function.
    pub(crate) fn signature_dependents(
        &self,
        roots: &[NodeId],
        allowed: &HashSet<EdgeKind>,
        type_only: &BTreeSet<NodeId>,
    ) -> Vec<NodeEntry> {
        bfs_skipping_symbol_owner_files_excluding_files(
            &normalize_nodes(roots),
            self.traversal_edges().reverse_view(),
            None,
            Some(allowed),
            &HashSet::new(),
            type_only,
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
}

include!("test_runtime_edges.rs");
