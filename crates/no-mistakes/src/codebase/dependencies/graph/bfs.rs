fn bfs<'a>(
    starts: &'a [NodeId],
    edges: crate::edge_index::TraversalEdges<'a, NodeId, EdgeKind>,
    max_depth: Option<usize>,
    allowed: Option<&HashSet<EdgeKind>>,
    roles: Option<EdgeRoleView<'a>>,
) -> Vec<NodeEntry> {
    bfs_with_file_universe(starts, edges, max_depth, allowed, None, None, roles)
}

fn bfs_in_file_universe<'a>(
    starts: &'a [NodeId],
    edges: crate::edge_index::TraversalEdges<'a, NodeId, EdgeKind>,
    max_depth: Option<usize>,
    allowed: Option<&HashSet<EdgeKind>>,
    file_universe: &crate::fx::PathSet,
    roles: Option<EdgeRoleView<'a>>,
) -> Vec<NodeEntry> {
    bfs_with_file_universe(starts, edges, max_depth, allowed, Some(file_universe), None, roles)
}

fn bfs_excluding_files<'a>(
    starts: &'a [NodeId],
    edges: crate::edge_index::TraversalEdges<'a, NodeId, EdgeKind>,
    max_depth: Option<usize>,
    allowed: Option<&HashSet<EdgeKind>>,
    excluded: &HashSet<PathBuf>,
    roles: Option<EdgeRoleView<'a>>,
) -> Vec<NodeEntry> {
    bfs_with_file_universe(starts, edges, max_depth, allowed, None, Some(excluded), roles)
}

fn bfs_with_file_universe<'a>(
    starts: &'a [NodeId],
    edges: crate::edge_index::TraversalEdges<'a, NodeId, EdgeKind>,
    max_depth: Option<usize>,
    allowed: Option<&HashSet<EdgeKind>>,
    file_universe: Option<&crate::fx::PathSet>,
    excluded: Option<&HashSet<PathBuf>>,
    roles: Option<EdgeRoleView<'a>>,
) -> Vec<NodeEntry> {
    // Working sets borrow NodeIds from `starts` / `edges`. Clone only when
    // emitting an owned NodeEntry — each extra HashSet/Vec insert would
    // otherwise bump every interned Arc.
    let mut visited: FxHashSet<&NodeId> = fx_set();
    let mut queue: VecDeque<(&NodeId, usize)> = VecDeque::new();
    let mut result: Vec<NodeEntry> = Vec::new();
    let mut result_idx: FxHashMap<&NodeId, usize> = fx_map();
    let mut dynamic_import_files: FxHashSet<&NodeId> = fx_set();

    for start in starts {
        if file_universe.is_some_and(|universe| !start.is_in_file_universe(universe)) {
            continue;
        }
        if excluded.is_some_and(|files| start.as_file().is_some_and(|path| files.contains(path))) {
            continue;
        }
        if visited.insert(start) {
            queue.push_back((start, 0));
        }
    }
    let root_nodes: FxHashSet<NodeId> = starts.iter().cloned().collect();

    let mut check_counter = 0u32;
    while let Some((node, depth)) = queue.pop_front().filter(|_| {
        check_counter += 1;
        !check_counter.is_multiple_of(256) || crate::invocation::check_timeout().is_ok()
    }) {
        if max_depth.is_some_and(|max| depth >= max) {
            continue;
        }

        if let Some(neighbors) = edges.neighbors(node) {
            for (neighbor, kind) in neighbors {
                if file_universe.is_some_and(|universe| !neighbor.is_in_file_universe(universe)) {
                    continue;
                }
                if excluded.is_some_and(|files| neighbor.as_file().is_some_and(|path| files.contains(path))) {
                    continue;
                }
                let from_is_dynamic_import_file = dynamic_import_files.contains(node);
                if from_is_dynamic_import_file && matches!(neighbor, NodeId::Symbol { .. }) {
                    continue;
                }
                let owner_bridge_allowed = symbol_owner_bridge_allowed(
                    node,
                    neighbor,
                    &root_nodes,
                    from_is_dynamic_import_file,
                );
                if is_symbol_owner_bridge(node, neighbor) && !owner_bridge_allowed {
                    continue;
                }
                if roles.is_some_and(|view| !view.admits(node, neighbor, *kind)) {
                    continue;
                }
                if !edge_allowed(node, neighbor, *kind, allowed, owner_bridge_allowed) {
                    continue;
                }

                let edge_role = || roles.map_or(ImportRoles::EMPTY, |view| view.get(node, neighbor, *kind));
                let from_uncertain = result_idx
                    .get(node)
                    .is_some_and(|&i| result[i].uncertain);
                let edge_uncertain = from_uncertain
                    || roles.is_some_and(|view| view.is_uncertain(node, neighbor, *kind));
                if visited.insert(neighbor) {
                    let next_depth = depth + 1;
                    if should_emit_node(node, neighbor, *kind, allowed, owner_bridge_allowed) {
                        let index = result.len();
                        result.push(NodeEntry {
                            node: neighbor.clone(),
                            depth: next_depth,
                            via: vec![*kind],
                            roles: edge_role(),
                            uncertain: edge_uncertain,
                        });
                        result_idx.insert(neighbor, index);
                    }
                    if *kind == EdgeKind::DynamicImport && matches!(neighbor, NodeId::File(_)) {
                        dynamic_import_files.insert(neighbor);
                    }
                    if should_expand_node(node, neighbor, owner_bridge_allowed) {
                        queue.push_back((neighbor, next_depth));
                    }
                } else if let Some(&index) = result_idx.get(neighbor) {
                    add_via_kind(&mut result[index], *kind);
                    result[index].roles = result[index].roles.union(edge_role());
                    if result[index].depth == depth + 1 {
                        result[index].uncertain &= edge_uncertain;
                    }
                }
            }
        }
    }

    result
}
