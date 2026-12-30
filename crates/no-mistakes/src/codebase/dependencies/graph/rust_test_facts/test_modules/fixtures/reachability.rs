use super::NodeId;
use crate::codebase::dependencies::graph::DepGraph;
use crate::fx::{FxHashSet, PathSet};
use std::collections::VecDeque;

pub(super) fn package_name_matches(spec: &str, packages: &FxHashSet<String>) -> bool {
    if packages.is_empty() {
        return false;
    }
    if packages.contains(spec) {
        return true;
    }
    if let Some((first, rest)) = spec.split_once('/') {
        if first.starts_with('@') {
            if let Some((second, _)) = rest.split_once('/') {
                return packages.contains(&format!("{first}/{second}"));
            }
            return packages.contains(spec);
        }
        return packages.contains(first);
    }
    false
}

pub(super) fn expand_reverse_reachable(
    graph: &DepGraph,
    frontier: Vec<NodeId>,
    visited: &mut FxHashSet<NodeId>,
    files: &mut PathSet,
) {
    let mut queue = VecDeque::new();
    for node in frontier {
        if let NodeId::File(path) = &node {
            files.insert(path.as_ref().to_path_buf());
        }
        if visited.insert(node.clone()) {
            queue.push_back(node);
        }
    }
    while let Some(current) = queue.pop_front() {
        if let NodeId::File(path) = &current {
            files.insert(path.as_ref().to_path_buf());
        }
        if let Some(neighbors) = graph.dependents_of_node(&current) {
            for (neighbor, _) in neighbors {
                if visited.insert(neighbor.clone()) {
                    queue.push_back(neighbor.clone());
                }
            }
        }
    }
}
