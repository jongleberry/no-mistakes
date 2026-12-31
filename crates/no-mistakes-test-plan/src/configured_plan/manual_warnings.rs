use super::{relative_path, HashSet, Path, PathBuf, TestFramework, Warning};
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, NodeId};
use no_mistakes_core::tests::configured_plan_candidates::bfs_path_find_set;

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
    let mut warnings = Vec::new();
    for group in calls.chunk_by(|a, b| a.0 == b.0) {
        let file = group[0].0;
        if !tests.contains(file)
            && bfs_path_find_set(graph, &NodeId::file(file), tests)
                .0
                .is_empty()
        {
            continue;
        }
        let relative = relative_path(root, file);
        warnings.extend(group.iter().map(|&(_, line, uncertain_runner)| Warning {
            r#type: "dynamic-resource-path".into(),
            file: relative.clone(),
            line: Some(line),
            message: if uncertain_runner { "Cannot verify the manual mock runner. The plan may miss a test. Import the runner directly from vitest or @jest/globals." } else { "Cannot resolve the manual mock target. The plan may miss a test. Use a literal module path." }.into(),
        }));
    }
    warnings
}
