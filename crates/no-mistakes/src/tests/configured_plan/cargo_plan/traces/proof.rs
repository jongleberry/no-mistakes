//! What a changed source file needs before a plan may narrow to its traces.
use super::dependency_selection_edge_admissible;
use no_mistakes::codebase::dependencies::graph::rust_test_facts::RustTestFacts;
use no_mistakes::codebase::dependencies::graph::{DepGraph, NodeId};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

/// Integration tests can run a binary without naming any source file. A file
/// that a binary uses is unproven until one of that package's integration
/// tests is among its traced tests.
pub(super) fn run_through_binary(
    facts: &RustTestFacts,
    graph: &DepGraph,
    changed: &Path,
    reached: &[PathBuf],
) -> bool {
    let start = NodeId::file(changed);
    let mut visited = crate::fx::FxHashSet::default();
    visited.insert(start.clone());
    let mut queue = VecDeque::from([start]);
    while let Some(node) = queue.pop_front() {
        if let Some(package) = node
            .as_file()
            .and_then(|file| facts.binary_entry_package(file))
        {
            if facts.has_integration_tests(package)
                && !reached
                    .iter()
                    .any(|test| facts.integration_test_of(test, package))
            {
                return true;
            }
        }
        let Some(neighbors) = graph.dependents_of_node(&node) else {
            continue;
        };
        for (neighbor, kind) in neighbors {
            let at_start = node.as_file() == Some(changed);
            if dependency_selection_edge_admissible(*kind, at_start)
                && visited.insert(neighbor.clone())
            {
                queue.push_back(neighbor.clone());
            }
        }
    }
    false
}
