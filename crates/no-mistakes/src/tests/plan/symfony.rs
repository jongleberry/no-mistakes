use super::{DepGraph, EdgeKind, HashSet, NodeId, PathParents, VecDeque};

/// Only follow registrations forward from a changed container. A class change
/// must not fan out through its container to every other service.
pub(in crate::tests) fn seed_services(
    graph: &DepGraph,
    visited: &mut HashSet<NodeId>,
    parents: &mut PathParents,
    queue: &mut VecDeque<NodeId>,
) {
    let mut index = 0;
    while let Some(current) = queue.get(index).cloned() {
        index += 1;
        let NodeId::File(path) = &current else {
            continue;
        };
        if !matches!(
            path.extension().and_then(|s| s.to_str()),
            Some("yaml" | "yml")
        ) {
            continue;
        }
        for (target, kind) in graph.dependencies_of_node(&current).into_iter().flatten() {
            if *kind == EdgeKind::PhpUse && visited.insert(target.clone()) {
                parents.insert(target.clone(), (current.clone(), *kind));
                queue.push_back(target.clone());
            }
        }
    }
}
