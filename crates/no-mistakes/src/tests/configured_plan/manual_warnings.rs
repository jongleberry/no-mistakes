use super::{relative_path, HashSet, Path, PathBuf, TestFramework, Warning};
use crate::codebase::dependencies::graph::{DepGraph, NodeId};
use crate::tests::configured_plan_candidates::bfs_path_find_set;

pub(super) fn collect(
    framework: TestFramework,
    graph: &DepGraph,
    root: &Path,
    changed: &[PathBuf],
    tests: &HashSet<PathBuf>,
) -> Vec<Warning> {
    if !matches!(framework, TestFramework::Vitest | TestFramework::Jest) {
        return Vec::new();
    }
    let mut calls = graph.unknown_manual_mocks(changed);
    calls.sort_unstable();
    calls.dedup();
    calls.into_iter().filter(|(file,_)| {
        tests.contains(*file) || !bfs_path_find_set(graph,&NodeId::file(file),tests).0.is_empty()
    }).map(|(file,line)| Warning {
        r#type: "dynamic-resource-path".into(),
        file: relative_path(root,file),
        line: Some(line),
        message: "Cannot resolve the manual mock target. The plan may miss a test. Use a literal module path.".into(),
    }).collect()
}
