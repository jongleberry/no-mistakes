// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
#[doc(hidden)]
pub fn dependency_selection_edge_admissible(
    kind: EdgeKind,
    at_start: bool,
) -> bool {
    !matches!(kind, EdgeKind::SymbolImportUnknown | EdgeKind::RustMod)
        && (at_start || kind != EdgeKind::RustReexport)
}

pub fn bfs_path_find_set(
    graph: &DepGraph,
    start: &NodeId,
    test_files: &HashSet<PathBuf>,
) -> (ReachableTestPaths, PathParents) {
    bfs_path_find_set_from(graph, std::slice::from_ref(start), test_files)
}

/// One search from several starts, as if they were one node.
pub fn bfs_path_find_set_from(
    graph: &DepGraph,
    starts: &[NodeId],
    test_files: &HashSet<PathBuf>,
) -> (ReachableTestPaths, PathParents) {
    search_from(graph, starts, test_files, false, None)
}

fn search_from(
    graph: &DepGraph,
    starts: &[NodeId],
    test_files: &HashSet<PathBuf>,
    php_support: bool,
    scope: Option<&dotnet_links::Scope>,
) -> (ReachableTestPaths, PathParents) {
    let mut queue = VecDeque::new();
    let mut parents: PathParents = HashMap::new();
    let mut visited = HashSet::new();
    queue.extend(starts.iter().cloned());
    visited.extend(starts.iter().cloned());
    super::plan::symfony::seed_services(graph, &mut visited, &mut parents, &mut queue);
    let later = StrongestFirst::new(starts);
    run_bfs_set(graph, (starts, php_support, scope), test_files, visited, parents, queue, later)
}

/// One search from scoped importer files entered via `(package, importer, kind)`.
pub(super) fn bfs_path_find_set_prefixed(
    graph: &DepGraph,
    prefixed: &[(NodeId, NodeId, EdgeKind)],
    test_files: &HashSet<PathBuf>,
) -> (ReachableTestPaths, PathParents) {
    let mut queue = VecDeque::new();
    let mut parents: PathParents = HashMap::new();
    let mut visited = HashSet::new();
    let later = StrongestFirst::seed_prefixed(prefixed, &mut visited, &mut parents, &mut queue);
    run_bfs_set(graph, (&[], false, None), test_files, visited, parents, queue, later)
}

fn run_bfs_set(
    graph: &DepGraph,
    (starts, php_support, scope): (&[NodeId], bool, Option<&dotnet_links::Scope>),
    test_files: &HashSet<PathBuf>,
    mut visited: HashSet<NodeId>,
    mut parents: PathParents,
    mut queue: VecDeque<NodeId>,
    mut later: StrongestFirst,
) -> (ReachableTestPaths, PathParents) {
    let mut reachable = Vec::new();
    // A native visit and an unrestricted visit have different successors.
    // Re-expand a node once if a later route lifts the project restriction,
    // keeping the original shortest parent and emitting each test only once.
    let mut unrestricted = HashSet::new();
    let mut revisit = VecDeque::new();
    while let Some((current, repeated)) = queue
        .pop_front()
        .or_else(|| later.resume(&mut visited, &mut parents, &mut queue))
        .map(|node| (node, false))
        .or_else(|| revisit.pop_front().map(|node| (node, true)))
    {
        if let NodeId::File(path) = &current {
            if !repeated && !starts.contains(&current) && test_files.contains(path.as_ref()) {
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
            let mixed = !unrestricted.is_empty() && unrestricted.contains(&current);
            for (neighbor, kind) in neighbors {
                // Package membership can lead back through an arbitrary
                // package root. It does not identify a user of a test helper.
                if php_support && *kind == EdgeKind::PhpPackage {
                    continue;
                }
                let at_start = starts.contains(&current);
                if !dependency_selection_edge_admissible(*kind, at_start) {
                    continue;
                }
                let seen = visited.contains(neighbor);
                if let Some(scope) = scope {
                    if mixed || !dotnet_links::native(*kind) {
                        if unrestricted.insert(neighbor.clone()) && seen {
                            revisit.push_back(neighbor.clone());
                        }
                    } else if !seen && !scope.allows(&current, neighbor) {
                        continue;
                    }
                }
                if !seen {
                    if later.defers(&current, neighbor, *kind) {
                        continue;
                    }
                    visited.insert(neighbor.clone());
                    parents.insert(neighbor.clone(), (current.clone(), *kind));
                    queue.push_back(neighbor.clone());
                }
            }
        }
    }
    // A later resource path can make an earlier native hit unrestricted.
    // Decide only after all revisits have completed.
    if let Some(scope) = scope {
        reachable.retain(|(test, _)| unrestricted.contains(test) || scope.runnable(test));
    }
    (reachable, parents)
}
