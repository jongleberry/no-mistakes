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
        self.isolating_builds(true, |scope| {
            let roles = EdgeRoleView::reverse(self).scoped(scope);
            bfs_excluding_files(
                &roots,
                self.traversal_edges().reverse_view(),
                max_depth,
                allowed,
                excluded,
                Some(roles),
            )
        })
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
        self.isolating_builds(true, |scope| {
            let roles = EdgeRoleView::reverse(self).scoped(scope);
            bfs_skipping_symbol_owner_files_excluding_files(
                &roots,
                self.traversal_edges().reverse_view(),
                max_depth,
                allowed,
                excluded,
                Some(roles),
                None,
            )
        })
    }

    pub(crate) fn signature_callers(
        &self,
        roots: &[NodeId],
        allowed: &HashSet<EdgeKind>,
    ) -> Vec<NodeEntry> {
        bfs_skipping_symbol_owner_files_excluding_files(
            &normalize_nodes(roots),
            self.traversal_edges().reverse_view(),
            None,
            Some(allowed),
            &HashSet::new(),
            Some(EdgeRoleView::reverse(self)),
            Some(&self.selector_import_sites.bare_import_edges),
        )
    }

    pub fn deps_of_excluding_files(
        &self,
        roots: &[NodeId],
        allowed: Option<&HashSet<EdgeKind>>,
        excluded: &HashSet<PathBuf>,
    ) -> Vec<NodeEntry> {
        let roots = normalize_nodes(roots);
        self.isolating_builds(false, |scope| {
            let roles = EdgeRoleView::forward(self).scoped(scope);
            bfs_excluding_files(
                &roots,
                self.traversal_edges(),
                None,
                allowed,
                excluded,
                Some(roles),
            )
        })
    }
}

include!("test_runtime_edges.rs");
