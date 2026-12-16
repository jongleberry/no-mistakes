// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
pub(in crate::tests) fn dependency_selection_edge_admissible(kind: EdgeKind) -> bool {
    !matches!(kind, EdgeKind::SymbolImportUnknown | EdgeKind::RustMod)
}

pub(super) fn bfs_path_find_set(
    graph: &DepGraph,
    start: &NodeId,
    test_files: &HashSet<PathBuf>,
) -> (ReachableTestPaths, PathParents) {
    let mut queue = VecDeque::new();
    let mut parents: PathParents = HashMap::new();
    let mut visited = HashSet::new();
    let mut reachable = Vec::new();
    queue.push_back(start.clone());
    visited.insert(start.clone());
    while let Some(current) = queue.pop_front() {
        if let NodeId::File(path) = &current {
            if current != *start && test_files.contains(path.as_ref()) {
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
                if dependency_selection_edge_admissible(*kind) && !visited.contains(neighbor) {
                    visited.insert(neighbor.clone());
                    parents.insert(neighbor.clone(), (current.clone(), *kind));
                    queue.push_back(neighbor.clone());
                }
            }
        }
    }
    (reachable, parents)
}
