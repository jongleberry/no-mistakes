//! Reverse graph reachability from a changed file to documented library inputs.
use crate::tests::configured_plan_candidates::dependency_selection_edge_admissible;
use no_mistakes::codebase::dependencies::graph::{DepGraph, NodeId};
use no_mistakes::fx::{FxHashMap, FxHashSet, PathSet};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

/// Returns the documented library packages whose source files transitively use
/// `changed`. This covers ordinary resources such as `include_str!` data: the
/// resource is not itself documentation, but a changed resource can change the
/// behavior exercised by a crate's examples.
pub(super) fn dependent_input_packages(
    graph: &DepGraph,
    changed: &Path,
    inputs: &FxHashMap<PathBuf, PathSet>,
) -> PathSet {
    let start = NodeId::file(changed);
    let mut packages = PathSet::default();
    let mut visited = FxHashSet::default();
    visited.insert(start.clone());
    let mut queue = VecDeque::from([start]);
    while let Some(node) = queue.pop_front() {
        let Some(neighbors) = graph.dependents_of_node(&node) else {
            continue;
        };
        let at_start = node.as_file() == Some(changed);
        for (neighbor, kind) in neighbors {
            if !dependency_selection_edge_admissible(*kind, at_start) {
                continue;
            }
            if !visited.insert(neighbor.clone()) {
                continue;
            }
            if let Some(file) = neighbor.as_file() {
                if let Some(owners) = inputs.get(file) {
                    packages.extend(owners.iter().cloned());
                    continue;
                }
            }
            queue.push_back(neighbor.clone());
        }
    }
    packages
}
