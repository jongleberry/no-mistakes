impl DepGraph {
    /// Compute strongly connected components over canonical `EdgeKind::Call` edges,
    /// returning `node -> scc_id` only for nodes that belong to a cycle (component
    /// size >= 2, or size == 1 with a direct self-edge).
    pub fn call_sccs_excluding(&self, excluded: &FxHashSet<&NodeId>) -> FxHashMap<NodeId, usize> {
        let edges = self.traversal_edges();
        let mut seeds: Vec<&NodeId> = self
            .callable_nodes
            .iter()
            .filter(|node| !excluded.contains(*node))
            .collect();
        seeds.sort();
        seeds.dedup();

        let mut next_index: usize = 0;
        let mut index_of: FxHashMap<&NodeId, usize> = fx_map();
        let mut lowlink: FxHashMap<&NodeId, usize> = fx_map();
        let mut on_stack: FxHashSet<&NodeId> = fx_set();
        let mut tarjan_stack: Vec<&NodeId> = Vec::new();
        let mut result: FxHashMap<NodeId, usize> = fx_map();
        let mut next_scc: usize = 0;

        // Iterative Tarjan DFS stack frames: (node, call neighbors, cursor)
        let mut frames: Vec<(&NodeId, Vec<&NodeId>, usize)> = Vec::new();

        for start in seeds {
            if index_of.contains_key(start) {
                continue;
            }
            let neighbors = call_neighbors(&edges, start, excluded);
            index_of.insert(start, next_index);
            lowlink.insert(start, next_index);
            next_index += 1;
            tarjan_stack.push(start);
            on_stack.insert(start);
            frames.push((start, neighbors, 0));

            while let Some((node, neighbors, cursor)) = frames.last_mut() {
                let node = *node;
                if *cursor < neighbors.len() {
                    let target = neighbors[*cursor];
                    *cursor += 1;
                    if let Some(&target_idx) = index_of.get(target) {
                        if on_stack.contains(target) {
                            let low = lowlink[node].min(target_idx);
                            lowlink.insert(node, low);
                        }
                    } else {
                        let target_neighbors = call_neighbors(&edges, target, excluded);
                        index_of.insert(target, next_index);
                        lowlink.insert(target, next_index);
                        next_index += 1;
                        tarjan_stack.push(target);
                        on_stack.insert(target);
                        frames.push((target, target_neighbors, 0));
                    }
                    continue;
                }
                frames.pop();
                if let Some((parent, _, _)) = frames.last() {
                    let low = lowlink[*parent].min(lowlink[node]);
                    lowlink.insert(*parent, low);
                }
                if lowlink[node] == index_of[node] {
                    let mut component = Vec::new();
                    while let Some(member) = tarjan_stack.pop() {
                        on_stack.remove(member);
                        component.push(member);
                        if member == node {
                            break;
                        }
                    }
                    let is_cycle = component.len() >= 2
                        || (component.len() == 1
                            && edges
                                .forward_neighbors(node)
                                .into_iter()
                                .flatten()
                                .any(|(target, kind)| *kind == EdgeKind::Call && target == node));
                    if is_cycle {
                        let scc_id = next_scc;
                        next_scc += 1;
                        for member in component {
                            result.insert(member.clone(), scc_id);
                        }
                    }
                }
            }
        }
        result
    }
}

fn call_neighbors<'a>(
    edges: &'a crate::edge_index::TraversalEdges<'a, NodeId, EdgeKind>,
    node: &NodeId,
    excluded: &FxHashSet<&NodeId>,
) -> Vec<&'a NodeId> {
    let Some(neighbors) = edges.forward_neighbors(node) else {
        return Vec::new();
    };
    neighbors
        .into_iter()
        .filter(|(target, kind)| **kind == EdgeKind::Call && !excluded.contains(*target))
        .map(|(target, _)| target)
        .collect()
}
