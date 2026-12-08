// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
use super::super::{
    bfs_path_find, impact_reason_label, path_confidence, relative_path, slash_node_name,
    via_details_from_edges, ImpactReason, SelectedTest,
};
use crate::tests::configured_plan::lockfile_seeds::package_scope::{
    prefix_package_path, ScopedImporterStart,
};
use no_mistakes::codebase::dependencies::graph::{DepGraph, EdgeKind};
use no_mistakes::codebase::test_filter::TestFileFilter;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(super) struct LockfileSeedContext<'a> {
    pub(super) graph: &'a DepGraph,
    pub(super) test_filter: &'a TestFileFilter,
    pub(super) root: &'a Path,
    pub(super) lockfile_rel: &'a str,
}

pub(super) struct LockfileSeedState<'a> {
    pub(super) selected_map: &'a mut HashMap<PathBuf, SelectedTest>,
    pub(super) seeded_any_test: &'a mut bool,
}

pub(super) fn trace_lockfile_seed(
    context: LockfileSeedContext<'_>,
    state: LockfileSeedState<'_>,
    start: &ScopedImporterStart,
) {
    let LockfileSeedContext {
        graph,
        test_filter,
        root,
        lockfile_rel,
    } = context;
    let LockfileSeedState {
        selected_map,
        seeded_any_test,
    } = state;
    if let Some(test_path) = start
        .node
        .as_file()
        .filter(|path| test_filter.is_match(root, path))
    {
        *seeded_any_test = true;
        let (path, edges) = prefix_package_path(root, start, Vec::new(), Vec::new());
        insert_lockfile_candidate(root, test_path, lockfile_rel, path, edges, selected_map);
    }
    let (reachable_tests, path_parents) = bfs_path_find(graph, &start.node, test_filter, root);
    for (test_node, edge_path) in reachable_tests {
        if let Some(test_path) = test_node.as_file().map(Path::to_path_buf) {
            *seeded_any_test = true;
            let mut node_chain = vec![slash_node_name(&test_node, root)];
            let mut current = test_node.clone();
            while let Some((parent, _)) = path_parents.get(&current) {
                node_chain.push(slash_node_name(parent, root));
                current = parent.clone();
            }
            node_chain.reverse();
            let (path, edges) = prefix_package_path(root, start, node_chain, edge_path);
            insert_lockfile_candidate(root, &test_path, lockfile_rel, path, edges, selected_map);
        }
    }
}

fn insert_lockfile_candidate(
    root: &Path,
    test_path: &Path,
    lockfile_rel: &str,
    path: Vec<String>,
    edges: Vec<EdgeKind>,
    selected_map: &mut HashMap<PathBuf, SelectedTest>,
) {
    let confidence = path_confidence(&edges);
    let reason = ImpactReason {
        changed_file: lockfile_rel.to_string(),
        path,
        via: edges
            .iter()
            .map(|kind| impact_reason_label(*kind).to_string())
            .collect(),
        via_details: via_details_from_edges(&edges),
    };
    let entry = selected_map
        .entry(test_path.to_path_buf())
        .or_insert_with(|| SelectedTest {
            test_file: relative_path(root, test_path),
            confidence,
            targets: Vec::new(),
            reasons: Vec::new(),
        });
    entry.confidence = entry.confidence.max(confidence);
    if !entry.reasons.contains(&reason) {
        entry.reasons.push(reason);
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "trace_tests.rs"]
mod tests;
