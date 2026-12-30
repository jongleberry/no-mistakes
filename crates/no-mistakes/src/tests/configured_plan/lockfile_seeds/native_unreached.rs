use crate::tests::configured_plan_candidates::dependency_selection_edge_admissible;
use crate::tests::plan::relative_path;
use crate::tests::Warning;
use no_mistakes::codebase::dependencies::graph::{DepGraph, NodeId};
use std::collections::{BTreeSet, HashSet, VecDeque};
use std::path::{Path, PathBuf};

/// Find non-test files referencing any native lockfile module node that no
/// reached test depends on.
pub(in crate::tests) fn unreached_native_importers(
    root: &Path,
    graph: &DepGraph,
    native_nodes: &BTreeSet<NodeId>,
    reached_tests: impl IntoIterator<Item = PathBuf>,
    is_test: impl Fn(&Path) -> bool,
) -> Vec<String> {
    let mut matching_files = BTreeSet::new();
    for module in native_nodes {
        for (dependent, kind) in graph.dependents_of_node(module).into_iter().flatten() {
            if !dependency_selection_edge_admissible(*kind, true) {
                continue;
            }
            if let Some(path) = dependent.as_file().filter(|path| !is_test(path)) {
                matching_files.insert(path.to_path_buf());
            }
        }
    }
    if matching_files.is_empty() {
        return Vec::new();
    }
    let mut visited = HashSet::new();
    let mut queue = VecDeque::new();
    for test in reached_tests {
        let node = NodeId::file(test);
        if visited.insert(node.clone()) {
            queue.push_back(node);
        }
    }
    while let Some(current) = queue.pop_front() {
        for (target, kind) in graph.dependencies_of_node(&current).into_iter().flatten() {
            if matches!(target, NodeId::Module(_))
                || !dependency_selection_edge_admissible(*kind, false)
            {
                continue;
            }
            if visited.insert(target.clone()) {
                queue.push_back(target.clone());
            }
        }
    }
    let mut unreached: Vec<String> = matching_files
        .into_iter()
        .filter(|path| !visited.contains(&NodeId::file(path)))
        .map(|path| relative_path(root, &path))
        .collect();
    unreached.sort();
    unreached
}

pub(in crate::tests) fn untraceable_package_importer_warning(
    lockfile: &str,
    package_name: &str,
    files: &[String],
) -> Warning {
    let message = if files.len() == 1 {
        format!(
            "`{lockfile}` changed `{package_name}`; matching file `{}` does not reach a configured test. Run the affected suite or enable unaccountedChangedFilesFallback.",
            files[0]
        )
    } else {
        let list = files
            .iter()
            .map(|file| format!("`{file}`"))
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "`{lockfile}` changed `{package_name}`; matching files {list} do not reach a configured test. Run the affected suite or enable unaccountedChangedFilesFallback."
        )
    };
    Warning {
        r#type: "package-dependency-untraceable".to_string(),
        message,
        file: lockfile.to_string(),
        line: None,
    }
}

pub(in crate::tests) fn record_unreached_importer(
    root: &Path,
    graph: &DepGraph,
    native_nodes: Option<&BTreeSet<NodeId>>,
    reached_tests: impl IntoIterator<Item = PathBuf>,
    is_test: impl Fn(&Path) -> bool,
    on_found: impl FnOnce(Vec<String>),
) {
    if let Some(nodes) = native_nodes {
        let unreached = unreached_native_importers(root, graph, nodes, reached_tests, is_test);
        if !unreached.is_empty() {
            on_found(unreached);
        }
    }
}
