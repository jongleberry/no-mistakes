pub(crate) fn site_source_node(site: &ResolvedCallSite) -> NodeId {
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
#[derive(Default)]
pub(crate) struct TestRuntimeCalls {
    sites: FxHashMap<usize, Vec<ResolvedCallSite>>,
    overlay: crate::edge_index::SetupEdgeOverlay<NodeId, EdgeKind>,
}

impl TestRuntimeEdges {
    pub(crate) fn calls(&self, graph: &DepGraph, loaded: &FxHashSet<PathBuf>) -> TestRuntimeCalls {
        let mut sites = fx_map();
        let mut removed = fx_set();
        let mut retained = fx_set();
        for (file, imports) in &self.call_entries {
            let Some(indices) = graph.call_sites_by_file.get(file) else {
                continue;
            };
            for index in indices.clone() {
                let site = &graph.resolved_call_sites[index];
                let mut redirected = false;
                let mut targets = Vec::new();
                for candidate in site.targets() {
                    let redirect = match candidate.target {
                        KnownCallTargetRef::ModuleExport {
                            specifier,
                            export_path,
                            ..
                        } => imports
                            .get(specifier)
                            .map(|entry| (entry, specifier, export_path)),
                        _ => None,
                    };
                    let Some((entry, specifier, export)) = redirect else {
                        targets.extend(candidate.node.cloned());
                        continue;
                    };
                    redirected = true;
                    // A full mock cuts the entry from this root's load closure.
                    if loaded.contains(entry.as_ref()) {
                        let member = graph
                            .import_targets
                            .get(file)
                            .and_then(|targets| targets.runtime_members.get(specifier))
                            .and_then(|members| members.get(export));
                        if let Some(node) = member {
                            targets.push(node.clone());
                        } else {
                            targets.extend(
                                graph
                                    .resolve_exported_callable_root(entry, export)
                                    .unwrap_or_default(),
                            );
                        }
                    }
                }
                let caller = site_source_node(site);
                let edge = |target: &NodeId| {
                    CanonicalEdge::new(caller.clone(), target.clone(), EdgeKind::Call)
                };
                if redirected {
                    removed.extend(site.target_nodes().map(edge));
                    targets.sort();
                    targets.dedup();
                    retained.extend(targets.iter().map(edge));
                    if loaded.contains(&site.file) {
                        for target in &targets {
                            add_runtime_callbacks(graph, site, target, &mut retained, &mut sites);
                        }
                    }
                    // Ownership checks compare parameter IDs with the exact callee.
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
                } else {
                    retained.extend(site.target_nodes().map(edge));
                }
            }
        }
        // A second occurrence can still contribute the same canonical edge.
        removed.retain(|edge| !retained.contains(edge));
        let mut overlay = crate::edge_index::SetupEdgeOverlay::from_setup_edges(
            &graph.edges,
            retained.into_iter().collect(),
            |(node, kind)| adjacency_sort_key(node, *kind),
        );
        overlay.remove_base_edges(&graph.edges, removed);
        TestRuntimeCalls { sites, overlay }
    }
}

impl TestRuntimeCalls {
    pub(crate) fn callers<'a>(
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

    pub(crate) fn sources(&self, graph: &DepGraph, roots: &[NodeId]) -> FxHashSet<NodeId> {
        graph.call_source_nodes_with_edges(
            roots,
            CallTraversal::Transitive,
            None,
            crate::edge_index::TraversalEdges::new(&graph.edges, Some(&self.overlay)),
        )
    }
}

fn add_runtime_callbacks(
    graph: &DepGraph,
    outer: &ResolvedCallSite,
    target: &NodeId,
    retained: &mut FxHashSet<CanonicalEdge<NodeId, EdgeKind>>,
    sites: &mut FxHashMap<usize, Vec<ResolvedCallSite>>,
) {
    let Some(callbacks) = graph
        .import_targets
        .get(&outer.file)
        .and_then(|file| file.runtime_callbacks.get(&(outer.offset, target.clone())))
    else {
        return;
    };
    for call in callbacks {
        let Some(indices) = graph.call_sites_by_file.get(&call.file) else {
            continue;
        };
        let Some(index) = indices.clone().find(|&i| {
            let base = &graph.resolved_call_sites[i];
            base.offset == call.offset && base.source_callee == call.source_callee
        }) else {
            continue;
        };
        for node in call.target_nodes() {
            retained.insert(CanonicalEdge::new(
                site_source_node(call),
                node.clone(),
                EdgeKind::Call,
            ));
            sites.entry(index).or_default().push(ResolvedCallSite {
                target_node: Some(node.clone()),
                ..call.clone()
            });
        }
    }
}
