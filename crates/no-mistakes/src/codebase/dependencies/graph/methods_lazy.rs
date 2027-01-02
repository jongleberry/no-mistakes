impl DepGraph {
    /// Reachable resource reads that produced no edge: a dynamic path, pattern, or
    /// `cwd`, and a glob that cannot be parsed.
    pub fn resource_diagnostics(&self) -> &[ResourceGraphDiagnostic] {
        &self.resource_diagnostics
    }

    pub fn dotnet_solution_errors(
        &self,
    ) -> &[crate::codebase::dotnet::DotnetSolutionDiagnostic] {
        &self.dotnet_solution_errors
    }

    /// Return every static call site that created the `consumer → resource`
    /// edge, in deterministic call-site order.
    pub fn resource_edge_details(
        &self,
        consumer: &Path,
        resource: &Path,
    ) -> Option<&[ResourceCallSite]> {
        let key = (
            crate::codebase::ts_resolver::normalize_path(consumer),
            crate::codebase::ts_resolver::normalize_path(resource),
        );
        self.resource_edge_details.get(&key).map(Vec::as_slice)
    }

    fn traversal_edges(&self) -> crate::edge_index::TraversalEdges<'_, NodeId, EdgeKind> {
        let overlay = if self.vitest_setup_projects.is_empty() {
            None
        } else {
            Some(&self.effective_edges.get_or_init(|| SetupTraversal::new(self)).overlay)
        };
        crate::edge_index::TraversalEdges::new(&self.edges, overlay)
    }

    #[doc(hidden)]
    pub fn parse_error(&self, path: &Path) -> Option<&str> {
        self.parse_errors.get(path).map(String::as_str)
    }

    /// Every file whose facts could not be collected, with the reason. The
    /// order is unspecified, so a caller that reports these must sort.
    pub fn parse_errors(&self) -> impl Iterator<Item = (&Path, &str)> {
        self.parse_errors
            .iter()
            .map(|(path, error)| (path.as_path(), error.as_str()))
    }

    pub fn contains_file(&self, path: &Path) -> bool {
        self.traversal_edges().contains_forward(&NodeId::file(
            crate::codebase::ts_resolver::normalize_path(path),
        ))
    }
    /// Get the direct dependents (reverse edges) of a single node.
    pub fn dependents_of_node(&self, node: &NodeId) -> Option<DepNeighbors<'_>> {
        self.traversal_edges().reverse_neighbors(node)
    }

    /// Whether only parsed correspondence supplied this dependency.
    pub fn is_supplemental_reference(&self, from: &NodeId, to: &NodeId, kind: EdgeKind) -> bool {
        self.supplemental_references.contains(&(from.clone(), to.clone(), kind))
    }

    /// Get the direct dependencies (forward edges) of a single node.
    pub fn dependencies_of_node(&self, node: &NodeId) -> Option<DepNeighbors<'_>> {
        self.traversal_edges().forward_neighbors(node)
    }

    /// Find all nodes that `roots` transitively depend on (follow imports).
    pub fn deps_of(
        &self,
        roots: &[NodeId],
        max_depth: Option<usize>,
        allowed: Option<&HashSet<EdgeKind>>,
    ) -> Vec<NodeEntry> {
        let roots = normalize_nodes(roots);
        self.isolating_builds(false, |scope| {
            let roles = EdgeRoleView::forward(self).scoped(scope);
            bfs(&roots, self.traversal_edges(), max_depth, allowed, Some(roles))
        })
    }

    pub fn deps_of_in_file_universe(
        &self,
        roots: &[NodeId],
        max_depth: Option<usize>,
        allowed: Option<&HashSet<EdgeKind>>,
        file_universe: &crate::fx::PathSet,
    ) -> Vec<NodeEntry> {
        let roots = normalize_nodes(roots);
        self.isolating_builds(false, |scope| {
            let role_view = EdgeRoleView::forward(self).scoped(scope);
            bfs_in_file_universe(&roots, self.traversal_edges(), max_depth, allowed, file_universe, Some(role_view))
        })
    }

    /// Find all nodes that transitively reference `roots` (reverse direction).
    pub fn dependents_of(
        &self,
        roots: &[NodeId],
        max_depth: Option<usize>,
        allowed: Option<&HashSet<EdgeKind>>,
    ) -> Vec<NodeEntry> {
        let roots = normalize_nodes(roots);
        self.isolating_builds(true, |scope| {
            let roles = EdgeRoleView::reverse(self).scoped(scope);
            bfs(&roots, self.traversal_edges().reverse_view(), max_depth, allowed, Some(roles))
        })
    }

    /// Reverse traversal for symbol roots. The graph includes file -> symbol
    /// bridge edges so file-level roots can expose exported symbols, but a
    /// symbol root must not widen back to any symbol's owning file.
    pub fn dependents_of_symbol_nodes(
        &self,
        roots: &[NodeId],
        max_depth: Option<usize>,
        allowed: Option<&HashSet<EdgeKind>>,
    ) -> Vec<NodeEntry> {
        let roots = normalize_nodes(roots);
        self.isolating_builds(true, |scope| {
            let role_view = EdgeRoleView::reverse(self).scoped(scope);
            bfs_skipping_symbol_owner_files(&roots, self.traversal_edges().reverse_view(), max_depth, allowed, Some(role_view))
        })
    }

    /// Find all files that import `symbol` from `file`, transitively.
    pub fn dependents_of_symbol(
        &self,
        file: &Path,
        symbol: &str,
        max_depth: Option<usize>,
        allowed: Option<&HashSet<EdgeKind>>,
        symbol_index: &SymbolIndex,
    ) -> Vec<NodeEntry> {
        self.dependents_of_symbol_excluding_files(
            file,
            symbol,
            max_depth,
            allowed,
            symbol_index,
            &HashSet::new(),
        )
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    #[doc(hidden)]
    pub fn has_reverse_node(&self, node: &NodeId) -> bool {
        self.traversal_edges().contains_reverse(node)
    }

    /// The external modules that some file imports, in unspecified order.
    #[doc(hidden)]
    pub fn imported_modules(&self) -> impl Iterator<Item = (&NodeId, &str)> {
        let nodes = self.traversal_edges().reverse_keys();
        nodes.filter_map(|node| match node {
            NodeId::Module(specifier) => Some((node, &**specifier)),
            _ => None,
        })
    }

    pub fn all_files(&self) -> impl Iterator<Item = &NodeId> {
        self.traversal_edges().forward_keys()
    }

    /// File targets of `ProcessSpawn` or `UnreadableLaunch` edges.
    pub fn spawned_files(&self) -> impl Iterator<Item = &Path> {
        self.traversal_edges()
            .iter_edges()
            .filter_map(|(_, to, kind)| {
                matches!(kind, EdgeKind::ProcessSpawn | EdgeKind::UnreadableLaunch)
                    .then(|| to.as_file())
                    .flatten()
            })
    }

    pub fn is_backend_route_file(&self, path: &Path) -> bool {
        self.backend_route_files.contains(path)
    }

    fn append_canonical_edges(&mut self, edges: Vec<Edge>) {
        if edges.is_empty() {
            return;
        }
        self.edges.extend_edges_preserving_ordinals(
            edges
                .into_iter()
                .map(|(from, to, kind)| CanonicalEdge::new(from, to, kind)),
        );
        sort_edge_index_adjacency(&mut self.edges);
        self.effective_edges = OnceLock::new();
    }
}
