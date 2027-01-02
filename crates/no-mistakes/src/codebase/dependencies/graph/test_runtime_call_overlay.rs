fn runtime_call_overlay(
    graph: &DepGraph,
    sites: &FxHashMap<usize, Vec<ResolvedCallSite>>,
) -> crate::edge_index::SetupEdgeOverlay<NodeId, EdgeKind> {
    let mut removed = fx_set();
    let mut retained = fx_set();
    let files: FxHashSet<_> = sites
        .keys()
        .map(|&index| &graph.resolved_call_sites[index].file)
        .collect();
    for file in files {
        for index in graph.call_sites_by_file[file].clone() {
            let site = &graph.resolved_call_sites[index];
            let caller = site_source_node(site);
            let edge = |target: &NodeId| {
                CanonicalEdge::new(caller.clone(), target.clone(), EdgeKind::Call)
            };
            if let Some(projected) = sites.get(&index) {
                removed.extend(site.target_nodes().map(edge));
                retained.extend(
                    projected
                        .iter()
                        .filter_map(|call| call.target_node.as_deref())
                        .map(edge),
                );
            } else {
                retained.extend(site.target_nodes().map(edge));
            }
        }
    }
    removed.retain(|edge| !retained.contains(edge));
    let mut overlay = crate::edge_index::SetupEdgeOverlay::from_setup_edges(
        &graph.edges,
        retained.into_iter().collect(),
        |(node, kind)| adjacency_sort_key(node, *kind),
    );
    overlay.remove_base_edges(&graph.edges, removed);
    overlay
}

impl TestRuntimeCalls {
    /// Earlier calls can still retain the same caller-to-callee edge.
    #[doc(hidden)]
    pub fn suppress_sites<'a>(
        &mut self,
        graph: &DepGraph,
        files: impl IntoIterator<Item = (&'a Path, &'a [u32])>,
    ) {
        let mut changed = false;
        for (file, offsets) in files {
            for index in graph
                .call_sites_by_file
                .get(file)
                .into_iter()
                .cloned()
                .flatten()
            {
                if offsets.contains(&graph.resolved_call_sites[index].offset) {
                    self.sites.insert(index, Vec::new());
                    changed = true;
                }
            }
        }
        if changed {
            self.overlay = runtime_call_overlay(graph, &self.sites);
        }
    }
}
