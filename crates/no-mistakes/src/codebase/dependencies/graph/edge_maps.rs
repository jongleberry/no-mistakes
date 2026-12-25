fn normalize_nodes(nodes: &[NodeId]) -> Vec<NodeId> {
    nodes
        .iter()
        .map(|node| match node {
            NodeId::File(path) => {
                NodeId::file(crate::codebase::ts_resolver::normalize_path(path.as_ref()))
            }
            NodeId::Symbol { file, symbol, callable_id } => NodeId::Symbol {
                file: FileNode::new(intern_node_path(crate::codebase::ts_resolver::normalize_path(file))),
                symbol: symbol.clone(),
                callable_id: *callable_id,
            },
            NodeId::Module(specifier) => NodeId::Module(specifier.clone()),
            NodeId::QueueJob { queue_file, job, queue } => NodeId::QueueJob {
                queue_file: FileNode::new(intern_node_path(crate::codebase::ts_resolver::normalize_path(queue_file))),
                job: job.clone(),
                queue: queue.clone(),
            },
            NodeId::WorkflowJob { workflow_file, job } => NodeId::workflow_job(
                crate::codebase::ts_resolver::normalize_path(workflow_file),
                job.clone(),
            ),
            NodeId::WorkflowStep { workflow_file, job, step } => NodeId::workflow_step(
                crate::codebase::ts_resolver::normalize_path(workflow_file),
                job.clone(),
                *step,
            ),
            NodeId::TrpcProcedure { router_file, procedure } => NodeId::trpc_procedure(
                crate::codebase::ts_resolver::normalize_path(router_file),
                procedure.clone(),
            ),
        })
        .collect()
}

/// Merge a flat list of edges into the forward map.
fn merge_edges(forward: &mut EdgeMap, edges: Vec<Edge>) {
    for (from, to, kind) in edges {
        forward.entry(from).or_default().push((to, kind));
    }
}

/// Seed isolated endpoints in the forward map, then merge. Language collectors
/// historically keep unused targets as graph members even without outgoing edges.
fn merge_seeded_edges(forward: &mut EdgeMap, edges: Vec<Edge>) {
    // Merging seeds every source. Only sinks still need a forward entry.
    for (_, to, _) in &edges {
        forward.entry(to.clone()).or_default();
    }
    merge_edges(forward, edges);
}

pub(crate) fn edge_index_from_forward_map(mut forward: EdgeMap) -> EdgeIndex<NodeId, EdgeKind> {
    // Preserve the historical graph-membership boundary: only nodes present in
    // the forward map count as graph nodes. Adjacency is normalized before a
    // source-ordered flatten so canonical edge ordinals retain the exact order
    // of the former global edge comparator without a repository-wide sort.
    sort_forward_adjacency_lists(&mut forward);
    EdgeIndex::from_normalized_forward_map_by_cached_source_key(
        forward,
        cached_node_sort_key,
        |nodes, edges, slice| {
            // FileNode orders raw path bytes. For portable UTF-8 file lists this
            // is already display order, without allocating a path key per edge.
            if slice.iter().all(|&ord| {
                matches!(&nodes[edges[ord as usize].from as usize], NodeId::File(path)
                    if path.to_str().is_some_and(|s| !s.contains('\\')))
            }) {
                slice.sort_by(|&a, &b| {
                    let ea = &edges[a as usize];
                    let eb = &edges[b as usize];
                    nodes[ea.from as usize]
                        .cmp(&nodes[eb.from as usize])
                        .then_with(|| ea.kind.sort_key().cmp(&eb.kind.sort_key()))
                });
            } else {
                slice.sort_by_cached_key(|&ord| {
                    let e = &edges[ord as usize];
                    adjacency_sort_key(&nodes[e.from as usize], e.kind)
                });
            }
        },
    )
}

#[cfg(any(test, feature = "test-instrumentation"))]
pub(crate) fn edge_index_from_maps(
    forward: EdgeMap,
    reverse: EdgeMap,
) -> EdgeIndex<NodeId, EdgeKind> {
    let _ = reverse;
    edge_index_from_forward_map(forward)
}

fn sort_edge_index_adjacency(index: &mut EdgeIndex<NodeId, EdgeKind>) {
    index.sort_adjacency_by_cached_key(|(node, kind)| adjacency_sort_key(node, **kind));
}

fn sort_forward_adjacency_lists(forward: &mut EdgeMap) {
    let normalize = |adj: &mut Vec<(NodeId, EdgeKind)>| {
        if adj.iter().all(|(node, _)| {
            matches!(node, NodeId::File(path)
            if path.to_str().is_some_and(|s| !s.contains('\\')))
        }) {
            adj.sort_by(|(a, x), (b, y)| {
                a.cmp(b).then_with(|| x.sort_key().cmp(&y.sort_key()))
            });
        } else {
            adj.sort_by_cached_key(|(n, k)| adjacency_sort_key(n, *k));
        }
        adj.dedup();
    };
    crate::perf_trace::trace("graph.forward_adjacency_normalization", || {
        forward
            .par_iter_mut()
            .for_each(|(_, adjacent)| normalize(adjacent));
    });
}
