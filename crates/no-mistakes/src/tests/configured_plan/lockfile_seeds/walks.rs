use super::{
    package_scope::{self, ScopedImporterStart},
    DepGraph, WorkspaceMap,
};
use std::collections::HashMap;

pub(in crate::tests) fn package_starts(
    graph: &DepGraph,
    prepared: &crate::tests::prepared_plan::PreparedTestPlanRequest,
    changes: &[crate::tests::prepared_plan::LockfileChangedPackage],
    workspace_map: &WorkspaceMap,
    one_search: bool,
) -> (
    package_scope::PackageSubpaths,
    Vec<Vec<ScopedImporterStart>>,
) {
    let subpaths = package_scope::PackageSubpaths::of(graph, prepared, changes);
    let starts = changes
        .iter()
        .map(|change| subpaths.start_nodes(graph, change, workspace_map, one_search))
        .collect();
    (subpaths, starts)
}

/// Keep only repeated walks. The key includes the ordered starts, package
/// prefixes and edge kinds, so a different scope or tie order gets its own BFS.
/// The graph and test catalog are fixed for the lifetime of this batch.
pub(in crate::tests) struct Walks<'a, T> {
    repeated: HashMap<&'a ScopedImporterStart, Option<T>>,
}

impl<'a, T> Walks<'a, T> {
    pub(in crate::tests) fn new(starts: &'a [Vec<ScopedImporterStart>]) -> Self {
        let mut seen = std::collections::HashSet::new();
        let repeated = starts
            .iter()
            .flatten()
            .filter(|start| !seen.insert(*start))
            .map(|start| (start, None))
            .collect();
        Self { repeated }
    }

    pub(in crate::tests) fn trace(
        &mut self,
        start: &ScopedImporterStart,
        walk: impl FnOnce() -> T,
    ) -> T
    where
        T: Clone,
    {
        match self.repeated.get_mut(start) {
            Some(result) => result.get_or_insert_with(walk).clone(),
            None => walk(),
        }
    }
}
