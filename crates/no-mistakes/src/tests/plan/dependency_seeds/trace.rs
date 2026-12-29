use super::super::{
    bfs_path_find_from, bfs_path_find_prefixed, path_confidence, relative_path, SelectedTest,
};
use crate::tests::configured_plan::lockfile_seeds::package_scope::ScopedImporterStart;
use crate::tests::plan_types::{PackageReasons, PathNode};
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

pub(super) fn trace_lockfile_seed(
    reasons: &mut PackageReasons,
    context: LockfileSeedContext<'_>,
    start: &ScopedImporterStart,
) -> HashMap<PathBuf, SelectedTest> {
    let LockfileSeedContext {
        graph,
        test_filter,
        root,
        lockfile_rel,
    } = context;
    let mut selected_map = HashMap::new();
    let (reachable_tests, path_parents) = match start {
        ScopedImporterStart::Direct(nodes) => {
            if let Some(test_path) = nodes[0]
                .as_file()
                .filter(|path| test_filter.is_match(root, path))
            {
                let path = vec![reasons.name(&nodes[0], root)];
                insert_lockfile_candidate(
                    reasons,
                    root,
                    test_path,
                    lockfile_rel,
                    path,
                    Vec::new(),
                    &mut selected_map,
                );
            }
            bfs_path_find_from(graph, nodes, test_filter, root)
        }
        ScopedImporterStart::Prefixed(prefixed) => {
            bfs_path_find_prefixed(graph, prefixed, test_filter, root)
        }
    };
    crate::tests::setup_candidates::Trace::package(start, &path_parents, lockfile_rel).merge(
        root,
        graph,
        test_filter,
        &mut selected_map,
    );
    for (test_node, edge_path) in reachable_tests {
        if let Some(test_path) = test_node.as_file().map(Path::to_path_buf) {
            let file = relative_path(root, &test_path);
            if reasons.count_only(&file) {
                selected_map
                    .entry(test_path)
                    .or_insert_with(|| SelectedTest::without_reasons(file));
                continue;
            }
            let mut node_chain = vec![reasons.name(&test_node, root)];
            let mut current = test_node;
            while let Some((parent, _)) = path_parents.get(&current) {
                node_chain.push(reasons.name(parent, root));
                current = parent.clone();
            }
            node_chain.reverse();
            insert_lockfile_candidate(
                reasons,
                root,
                &test_path,
                lockfile_rel,
                node_chain,
                edge_path,
                &mut selected_map,
            );
        }
    }
    selected_map
}

fn insert_lockfile_candidate(
    reasons: &mut PackageReasons,
    root: &Path,
    test_path: &Path,
    lockfile_rel: &str,
    path: Vec<PathNode>,
    edges: Vec<EdgeKind>,
    selected_map: &mut HashMap<PathBuf, SelectedTest>,
) {
    let confidence = path_confidence(&edges);
    let reason = reasons.reason(lockfile_rel, path, edges);
    let entry = selected_map
        .entry(test_path.to_path_buf())
        .or_insert_with(|| SelectedTest {
            kind: None,
            native_scope: Default::default(),
            test_file: relative_path(root, test_path),
            confidence,
            targets: Vec::new(),
            reasons: Vec::new(),
        });
    entry.confidence = entry.confidence.max(confidence);
    entry.reasons.push(reason);
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "trace_tests.rs"]
mod tests;
