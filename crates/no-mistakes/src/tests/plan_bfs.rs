pub(crate) fn slash_node_name(node: &NodeId, root: &Path) -> String {
    match node {
        NodeId::File(p) => no_mistakes::codebase::ts_source::relative_slash_path(root, p),
        NodeId::Symbol { file, symbol, .. } => {
            let rel = no_mistakes::codebase::ts_source::relative_slash_path(root, file);
            format!("{}#{}", rel, symbol)
        }
        NodeId::Module(specifier) => specifier.to_string(),
        NodeId::QueueJob { queue_file, job } => {
            let rel = no_mistakes::codebase::ts_source::relative_slash_path(root, queue_file);
            format!("{}#{}", rel, job)
        }
        NodeId::WorkflowJob { workflow_file, job } => {
            let rel = no_mistakes::codebase::ts_source::relative_slash_path(root, workflow_file);
            format!("{}#job:{job}", rel)
        }
        NodeId::WorkflowStep {
            workflow_file,
            job,
            step,
        } => {
            let rel = no_mistakes::codebase::ts_source::relative_slash_path(root, workflow_file);
            format!("{}#job:{job}/step:{step}", rel)
        }
        NodeId::TrpcProcedure {
            router_file,
            procedure,
        } => {
            let rel = no_mistakes::codebase::ts_source::relative_slash_path(root, router_file);
            format!("{}#procedure:{procedure}", rel)
        }
    }
}

pub(crate) fn relative_path(root: &Path, absolute: &Path) -> String {
    no_mistakes::codebase::ts_source::relative_slash_path(root, absolute)
}

fn changed_start_nodes(graph: &DepGraph, changed: &Path, include_symbols: bool) -> Vec<NodeId> {
    symbol_aware_start_nodes(graph, changed, None, include_symbols)
}

pub(crate) fn symbol_aware_start_nodes(
    graph: &DepGraph,
    file: &Path,
    symbol: Option<&String>,
    include_symbols: bool,
) -> Vec<NodeId> {
    if let Some(symbol) = symbol.filter(|_| include_symbols) {
        return vec![NodeId::symbol(file, symbol.clone())];
    }
    let file_node = NodeId::file(file);
    let mut starts = vec![file_node.clone()];
    if include_symbols {
        if let Some(neighbors) = graph.dependencies_of_node(&file_node) {
            starts.extend(neighbors.iter().filter_map(|(node, _)| match node {
                NodeId::Symbol {
                    file: symbol_file, ..
                } if symbol_file.as_ref() == file => Some(node.clone()),
                _ => None,
            }));
        }
    }
    starts.sort();
    starts.dedup();
    starts
}

pub(crate) type ReachableTestPaths = Vec<(NodeId, Vec<EdgeKind>)>;
pub(crate) type PathParents = HashMap<NodeId, (NodeId, EdgeKind)>;

/// Custom BFS path finder in the reverse (dependents) direction.
/// Returns reachable test nodes, and a map of node -> (parent, edge_kind) for shortest paths.
pub(crate) fn bfs_path_find(
    graph: &DepGraph,
    start: &NodeId,
    test_filter: &TestFileFilter,
    root: &Path,
) -> (ReachableTestPaths, PathParents) {
    bfs_path_find_from(graph, std::slice::from_ref(start), test_filter, root)
}

/// One search from several starts, as if they were one node.
pub(crate) fn bfs_path_find_from(
    graph: &DepGraph,
    starts: &[NodeId],
    test_filter: &TestFileFilter,
    root: &Path,
) -> (ReachableTestPaths, PathParents) {
    let mut queue = VecDeque::new();
    let mut parents: PathParents = HashMap::new();
    let mut visited = HashSet::new();
    let mut owner_widened_files = HashSet::new();
    let mut reachable = Vec::new();

    queue.extend(starts.iter().cloned());
    visited.extend(starts.iter().cloned());
    let mut later = StrongestFirst::new(starts);

    while let Some(current) = queue
        .pop_front()
        .or_else(|| later.resume(&mut visited, &mut parents, &mut queue))
    {
        if let NodeId::File(p) = &current {
            if !starts.contains(&current) && test_filter.is_match(root, p) {
                let mut edge_path = Vec::new();
                let mut curr_node = current.clone();
                while let Some((parent, kind)) = parents.get(&curr_node) {
                    edge_path.push(*kind);
                    curr_node = parent.clone();
                }
                edge_path.reverse();
                reachable.push((current.clone(), edge_path));
            }
        }

        if let Some(neighbors) = graph.dependents_of_node(&current) {
            for (neighbor, kind) in neighbors {
                // A re-export link counts only when its file is what changed.
                if *kind == EdgeKind::RustReexport && !starts.contains(&current) {
                    continue;
                }
                if owner_widened_files.contains(&current)
                    && !owner_widened_neighbor_allowed(
                        root,
                        test_filter,
                        graph,
                        neighbor,
                        neighbors,
                    )
                {
                    continue;
                }
                if let (NodeId::Symbol { file, .. }, NodeId::File(neighbor_file)) =
                    (&current, neighbor)
                {
                    if starts.contains(&current)
                        && file == neighbor_file
                        && !test_filter.is_match(root, neighbor_file)
                    {
                        continue;
                    }
                }
                if !visited.contains(neighbor) {
                    if later.defers(&current, neighbor, *kind) {
                        continue;
                    }
                    if let (NodeId::Symbol { file, .. }, NodeId::File(neighbor_file)) =
                        (&current, neighbor)
                    {
                        if file == neighbor_file {
                            owner_widened_files.insert(neighbor.clone());
                        }
                    }
                    if !visited.contains(neighbor) {
                        visited.insert(neighbor.clone());
                        parents.insert(neighbor.clone(), (current.clone(), *kind));
                        queue.push_back(neighbor.clone());
                    }
                }
            }
        }
    }

    (reachable, parents)
}

pub(crate) fn path_confidence(edges: &[EdgeKind]) -> Confidence {
    let mut conf = Confidence::High;
    for edge in edges {
        match edge {
            EdgeKind::HttpCall
            | EdgeKind::ProcessSpawn
            | EdgeKind::QueueEnqueue
            | EdgeKind::QueueWorker
            | EdgeKind::RouteRef
            | EdgeKind::Layout
            | EdgeKind::RouteTest
            | EdgeKind::Selector
            | EdgeKind::AssetImport
            | EdgeKind::ReactRender
            | EdgeKind::PackageDependency
            | EdgeKind::SwiftPackageDependency
            | EdgeKind::TerraformReference
            | EdgeKind::TerraformModuleRef
            | EdgeKind::TerraformOutputRef => return Confidence::Low,
            EdgeKind::DynamicImport
            | EdgeKind::ConditionalDynamicImport
            | EdgeKind::ConditionalRequire => {
                conf = Confidence::Medium;
            }
            _ => {}
        }
    }
    conf
}

include!("impact_reason_label.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "plan_bfs_tests.rs"]
mod bfs_tests;
