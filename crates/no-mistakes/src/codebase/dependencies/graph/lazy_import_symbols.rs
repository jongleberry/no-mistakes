fn push_unvisited_symbol_pair(
    visited_pairs: &mut FxHashSet<(Arc<Path>, Arc<str>)>,
    queue: &mut VecDeque<(Arc<Path>, Arc<str>)>,
    pair: (Arc<Path>, Arc<str>),
) {
    if !visited_pairs.contains(&pair) {
        visited_pairs.insert(pair.clone());
        queue.push_back(pair);
    }
}

fn bfs_skipping_symbol_owner_files(
    starts: &[NodeId],
    edges: crate::edge_index::TraversalEdges<'_, NodeId, EdgeKind>,
    max_depth: Option<usize>,
    allowed: Option<&HashSet<EdgeKind>>,
    roles: Option<EdgeRoleView<'_>>,
) -> Vec<NodeEntry> {
    bfs_skipping_symbol_owner_files_excluding_files(starts, edges, max_depth, allowed, &HashSet::new(), roles, None)
}

fn bfs_skipping_symbol_owner_files_excluding_files(
    starts: &[NodeId],
    edges: crate::edge_index::TraversalEdges<'_, NodeId, EdgeKind>,
    max_depth: Option<usize>,
    allowed: Option<&HashSet<EdgeKind>>,
    excluded: &HashSet<PathBuf>,
    roles: Option<EdgeRoleView<'_>>,
    skipped: Option<&FxHashSet<Edge>>,
) -> Vec<NodeEntry> {
    let mut visited: FxHashSet<(NodeId, Option<Arc<Path>>)> = fx_set();
    let mut queue: VecDeque<(NodeId, usize, Option<Arc<Path>>)> = VecDeque::new();
    let mut result: Vec<NodeEntry> = Vec::new();
    let mut result_idx: FxHashMap<NodeId, usize> = fx_map();
    let symbol_importer_files_by_owner = symbol_importer_files_by_owner(edges);
    let root_symbols: FxHashSet<(Arc<Path>, Arc<str>)> = starts
        .iter()
        .filter_map(|node| {
            if let NodeId::Symbol { file, symbol, .. } = node {
                Some((file.clone_arc(), symbol.clone_arc()))
            } else {
                None
            }
        })
        .collect();

    for s in starts {
        if excluded_node(s, excluded) {
            continue;
        }
        let state = (s.clone(), None);
        if !visited.contains(&state) {
            visited.insert(state);
            queue.push_back((s.clone(), 0, None));
        }
    }

    let mut check_counter = 0u32;
    while let Some((node, depth, owner_context)) = queue.pop_front().filter(|_| {
        check_counter += 1;
        !check_counter.is_multiple_of(256) || crate::invocation::check_timeout().is_ok()
    }) {
        if max_depth.is_some_and(|max| depth >= max) {
            continue;
        }

        if let Some(neighbors) = edges.reverse_neighbors(&node) {
            for (neighbor, kind) in neighbors {
                if let (
                    NodeId::Symbol {
                        file: owner,
                        symbol,
                        ..
                    },
                    NodeId::File(neighbor_file),
                ) = (&node, neighbor)
                {
                    if neighbor_file == owner
                        && root_symbols.contains(&(owner.clone_arc(), symbol.clone_arc()))
                    {
                        continue;
                    }
                }
                if let (Some(owner), NodeId::File(importer)) = (&owner_context, neighbor) {
                    if symbol_importer_files_by_owner
                        .get(owner.as_ref())
                        .is_some_and(|files| files.contains(importer.as_ref()))
                    {
                        continue;
                    }
                }
                if !allowed.is_none_or(|a| a.contains(kind)) {
                    continue;
                }
                if skipped.is_some_and(|edges| {
                    matches!(node, NodeId::File(_)) && matches!(neighbor, NodeId::Symbol { .. })
                        && edges.contains(&(neighbor.clone(), node.clone(), *kind))
                }) {
                    continue;
                }
                if excluded_node(neighbor, excluded) {
                    continue;
                }

                let next_depth = depth + 1;
                let next_owner_context = match (&node, neighbor) {
                    (NodeId::Symbol { file: owner, .. }, NodeId::File(neighbor_file))
                        if neighbor_file == owner =>
                    {
                        Some(owner.clone_arc())
                    }
                    _ => None,
                };
                let edge_role = roles.map_or(ImportRoles::EMPTY, |view| view.get(&node, neighbor, *kind));
                if visited.insert((neighbor.clone(), next_owner_context.clone())) {
                    if let Some(&idx) = result_idx.get(neighbor) {
                        add_via_kind(&mut result[idx], *kind);
                        result[idx].roles = result[idx].roles.union(edge_role);
                    } else {
                        let idx = result.len();
                        result.push(NodeEntry {
                            node: neighbor.clone(),
                            depth: next_depth,
                            via: vec![*kind],
                            roles: edge_role,
                            uncertain: false,
                        });
                        result_idx.insert(neighbor.clone(), idx);
                    }
                    queue.push_back((neighbor.clone(), next_depth, next_owner_context));
                } else if let Some(&idx) = result_idx.get(neighbor) {
                    add_via_kind(&mut result[idx], *kind);
                    result[idx].roles = result[idx].roles.union(edge_role);
                }
            }
        }
    }

    result
}

fn excluded_node(node: &NodeId, excluded: &HashSet<PathBuf>) -> bool {
    node.as_file().is_some_and(|path| excluded.contains(path))
}

fn symbol_importer_files_by_owner(
    edges: crate::edge_index::TraversalEdges<'_, NodeId, EdgeKind>,
) -> FxHashMap<Arc<Path>, FxHashSet<Arc<Path>>> {
    let mut map: FxHashMap<Arc<Path>, FxHashSet<Arc<Path>>> = fx_map();
    for target in edges.reverse_keys() {
        let NodeId::Symbol { file: owner, .. } = target else {
            continue;
        };
        let files = map.entry(owner.clone_arc()).or_insert_with(fx_set);
        for (importer, _) in edges.reverse_neighbors(target).into_iter().flatten() {
            match importer {
                NodeId::File(file) | NodeId::Symbol { file, .. } => {
                    files.insert(file.clone_arc());
                }
                _ => {}
            }
        }
    }
    map
}
