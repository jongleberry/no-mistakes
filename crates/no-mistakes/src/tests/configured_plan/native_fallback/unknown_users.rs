// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
use crate::tests::configured_plan_candidates::dependency_selection_edge_admissible;
use no_mistakes::codebase::dependencies::graph::{DepGraph, NodeId};
use no_mistakes::codebase::ts_source::SourceStore;
use std::collections::HashSet;
use std::path::Path;

/// Where the graph is known to miss tests. A test traced through such a file
/// does not prove that every affected test was found.
#[derive(Clone, Copy)]
pub(in crate::tests::configured_plan) struct UnknownUsers<'a> {
    pub(in crate::tests::configured_plan) graph: &'a DepGraph,
    pub(in crate::tests::configured_plan) sources: &'a SourceStore,
}

impl UnknownUsers<'_> {
    /// Whether `changed` is, or is used by, a file whose users are not all known.
    pub(super) fn reached_by(self, changed: &Path) -> bool {
        let Some(unknown) = self.sources.unknown_fixture_users() else {
            return false;
        };
        if unknown.is_empty() {
            return false;
        }
        let start = NodeId::file(changed);
        let mut seen = HashSet::from([start.clone()]);
        let mut pending = vec![start];
        while let Some(node) = pending.pop() {
            if node.as_file().is_some_and(|path| unknown.contains(path)) {
                return true;
            }
            let dependents = self.graph.dependents_of_node(&node).into_iter().flatten();
            for (dependent, kind) in dependents {
                if dependency_selection_edge_admissible(*kind) && seen.insert(dependent.clone()) {
                    pending.push(dependent.clone());
                }
            }
        }
        false
    }
}
