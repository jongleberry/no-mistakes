use anyhow::Result;
use no_mistakes_core::codebase::dependencies::graph::{
    DepGraph, EdgeKind, NodeId, TestRuntimeEdges,
};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

pub(super) fn collect(
    (graph, runtime): (&DepGraph, Option<&TestRuntimeEdges>),
    setup: &Path,
    visible_files: &no_mistakes_core::fx::PathSet,
    initial_mocks: &HashSet<PathBuf>,
    registrations: impl FnMut(&Path) -> Result<HashSet<PathBuf>>,
    mut eager_requires: impl FnMut(&Path) -> HashSet<PathBuf>,
    on_active: impl FnMut(&Path),
) -> Result<HashSet<PathBuf>> {
    let edges = runtime.map(|overlay| graph.test_runtime_edges(Some(overlay)));
    let mut requires = HashMap::new();
    let helper_files = |excluded: &HashSet<PathBuf>| {
        let mut seen = HashSet::from([setup.to_path_buf()]);
        let mut queue = VecDeque::from([setup.to_path_buf()]);
        while let Some(file) = queue.pop_front() {
            let eager = requires
                .entry(file.clone())
                .or_insert_with(|| eager_requires(&file));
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
                    && no_mistakes_core::codebase::dependencies::extract::is_indexable(path)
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
