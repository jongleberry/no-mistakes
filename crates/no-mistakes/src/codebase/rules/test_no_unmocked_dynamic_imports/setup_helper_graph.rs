use crate::codebase::dependencies::graph::{DepGraph, EdgeKind, NodeId, TestRuntimeEdges};
use anyhow::Result;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

pub(super) fn collect(
    (graph, runtime): (&DepGraph, Option<&TestRuntimeEdges>),
    setup: &Path,
    visible_files: &crate::fx::PathSet,
    initial_mocks: &HashSet<PathBuf>,
    registrations: impl FnMut(&Path) -> Result<HashSet<PathBuf>>,
    mut eager_requires: impl FnMut(&Path) -> HashSet<PathBuf>,
    on_active: impl FnMut(&Path),
) -> Result<HashSet<PathBuf>> {
    let edges = runtime.map(|overlay| graph.test_runtime_edges(Some(overlay)));
    let mut requires = HashMap::new();
    let helper_files = |excluded: &HashSet<PathBuf>| {
        let expanded = runtime.and_then(|overlay| overlay.expand(excluded));
        let excluded = expanded.as_ref().unwrap_or(excluded);
        let mut seen = HashSet::from([setup.to_path_buf()]);
        let mut queue = VecDeque::from([setup.to_path_buf()]);
        while let Some(file) = queue.pop_front() {
            let eager = requires.entry(file.clone()).or_insert_with(|| {
                let paths = eager_requires(&file);
                runtime
                    .and_then(|overlay| overlay.expand(&paths))
                    .unwrap_or(paths)
            });
            let node = NodeId::file(file);
            let neighbors = match &edges {
                Some(edges) => edges.forward_neighbors(&node),
                None => graph.dependencies_of_node(&node),
            };
            for (node, kind) in neighbors.into_iter().flatten() {
                let Some(path) = node.as_file() else {
                    continue;
                };
                if !(matches!(kind, EdgeKind::Import | EdgeKind::WorkspaceImport)
                    || *kind == EdgeKind::Require && eager.contains(path))
                {
                    continue;
                }
                if visible_files.contains(path)
                    && !excluded.contains(path)
                    && crate::codebase::dependencies::extract::is_indexable(path)
                    && seen.insert(path.to_path_buf())
                {
                    queue.push_back(path.to_path_buf());
                }
            }
        }
        seen.remove(setup);
        seen
    };
    no_mistakes_rules_testing::test_no_unmocked_dynamic_imports::setup_helper_graph::collect(
        initial_mocks,
        helper_files,
        registrations,
        on_active,
    )
}
