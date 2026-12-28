#[doc(hidden)]
pub fn site_source_node(site: &ResolvedCallSite) -> NodeId {
    site.caller.as_deref().map_or_else(
        || NodeId::file(&site.file),
        |symbol| {
            site.caller_id.map_or_else(
                || NodeId::symbol(&site.file, symbol),
                |id| NodeId::callable(&site.file, symbol.to_string(), id),
            )
        },
    )
}

/// Per-occurrence targets for argument provenance and a sparse projection of
/// the same typed edges for forward and reverse traversal.
#[doc(hidden)]
#[derive(Default)]
pub struct TestRuntimeCalls {
    sites: FxHashMap<usize, Vec<ResolvedCallSite>>,
    overlay: crate::edge_index::SetupEdgeOverlay<NodeId, EdgeKind>,
}

impl TestRuntimeEdges {
    #[doc(hidden)]
    pub fn calls(
        &self,
        graph: &DepGraph,
        loaded: &FxHashSet<PathBuf>,
        roots: &[NodeId],
    ) -> TestRuntimeCalls {
        let mut sites = fx_map();
        let mut pending = Vec::new();
        for file in self.call_entries.keys() {
            let Some(indices) = graph.call_sites_by_file.get(file) else {
                continue;
            };
            for index in indices.clone() {
                let site = &graph.resolved_call_sites[index];
                let (redirected, mut targets) = self.project_targets(graph, loaded, file, site);
                if !redirected {
                    continue;
                }
                targets.sort();
                targets.dedup();
                if loaded.contains(file) {
                    for target in &targets {
                        self.add_runtime_callbacks(graph, loaded, site, target, &mut pending);
                    }
                }
                sites.insert(
                    index,
                    targets
                        .into_iter()
                        .map(|target| ResolvedCallSite {
                            target_node: Some(target),
                            ..site.clone()
                        })
                        .collect(),
                );
            }
        }
        // Exclude stale parameter targets before determining which callers run.
        // Each round consumes at least one new, reachable argument occurrence.
        for callback in &pending {
            sites.entry(callback.index).or_default();
        }
        loop {
            let overlay = runtime_call_overlay(graph, &sites);
            let mut calls = TestRuntimeCalls { sites, overlay };
            if pending.is_empty() {
                return calls;
            }
            let active = calls.sources(graph, roots);
            let before = pending.len();
            pending.retain(|callback| {
                if !active.contains(&callback.caller) {
                    return true;
                }
                calls
                    .sites
                    .entry(callback.index)
                    .or_default()
                    .extend(callback.targets.iter().cloned());
                false
            });
            if before == pending.len() {
                return calls;
            }
            sites = calls.sites;
        }
    }
}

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
                        .filter_map(|call| call.target_node.as_ref())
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
    pub fn suppress_sites(&mut self, graph: &DepGraph, file: &Path, offsets: &[u32]) {
        if !offsets.is_empty() {
            let Some(indices) = graph.call_sites_by_file.get(file) else {
                return;
            };
            for index in indices.clone() {
                if offsets.contains(&graph.resolved_call_sites[index].offset) {
                    self.sites.insert(index, Vec::new());
                }
            }
            self.overlay = runtime_call_overlay(graph, &self.sites);
        }
    }

    // External targets such as node:fs carry selector metadata without
    // producing repository edges. Classify them at the projected occurrence.
    #[doc(hidden)]
    pub fn effective_sites<'a>(
        &'a self,
        graph: &'a DepGraph,
    ) -> impl Iterator<Item = &'a ResolvedCallSite> + Clone {
        graph
            .resolved_call_sites
            .iter()
            .enumerate()
            .flat_map(move |(i, site)| {
                self.sites
                    .get(&i)
                    .map(Vec::as_slice)
                    .unwrap_or_else(|| std::slice::from_ref(site))
            })
    }

    #[doc(hidden)]
    pub fn callers<'a>(
        &'a self,
        index: usize,
        site: &'a ResolvedCallSite,
    ) -> impl Iterator<Item = (&'a NodeId, &'a ResolvedCallSite)> {
        let replacement = self.sites.get(&index);
        replacement
            .into_iter()
            .flatten()
            .filter_map(|call| call.target_node.as_ref().map(|target| (target, call)))
            .chain(
                site.target_nodes()
                    .filter(move |_| replacement.is_none())
                    .map(move |target| (target, site)),
            )
    }

    #[doc(hidden)]
    pub fn sources(&self, graph: &DepGraph, roots: &[NodeId]) -> FxHashSet<NodeId> {
        graph.call_source_nodes_with_edges(
            roots,
            CallTraversal::Transitive,
            None,
            crate::edge_index::TraversalEdges::new(&graph.edges, Some(&self.overlay)),
        )
    }
}

include!("test_runtime_callback_edges.rs");
