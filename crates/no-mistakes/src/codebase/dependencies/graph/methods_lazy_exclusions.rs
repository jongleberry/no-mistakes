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
            self.traversal_edges().reverse(),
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
            self.traversal_edges().reverse(),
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
            self.traversal_edges().forward(),
            None,
            allowed,
            excluded,
        )
    }

    pub(crate) fn deps_of_in_file_universe_excluding_files(
        &self,
        roots: &[NodeId],
        allowed: Option<&HashSet<EdgeKind>>,
        file_universe: &crate::fx::PathSet,
        excluded: &HashSet<PathBuf>,
    ) -> Vec<NodeEntry> {
        let roots = normalize_nodes(roots);
        bfs_in_file_universe_excluding_files(
            &roots,
            self.traversal_edges().forward(),
            None,
            allowed,
            file_universe,
            excluded,
        )
    }
}
