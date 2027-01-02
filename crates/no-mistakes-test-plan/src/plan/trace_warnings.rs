use super::{DepGraph, EdgeKind, HashSet, NodeId, Path, Warning, WarningKey};
use no_mistakes_core::tests::{push_resource_diagnostics_for_framework, TestFramework};

/// Follow the same edges as a detailed reason without allocating display paths.
pub(crate) fn collect_path_warnings<'a>(
    graph: &DepGraph,
    root: &Path,
    current: &'a NodeId,
    path: impl Iterator<Item = &'a (NodeId, EdgeKind)>,
    warnings: &mut Vec<Warning>,
    seen: &mut HashSet<WarningKey>,
) {
    collect_path_warnings_for_framework(graph, root, None, current, path, warnings, seen);
}

pub(crate) fn collect_path_warnings_for_framework<'a>(
    graph: &DepGraph,
    root: &Path,
    framework: Option<TestFramework>,
    mut current: &'a NodeId,
    path: impl Iterator<Item = &'a (NodeId, EdgeKind)>,
    warnings: &mut Vec<Warning>,
    seen: &mut HashSet<WarningKey>,
) {
    for (parent, kind) in path {
        if let Some(file) = current.as_file() {
            push_resource_diagnostics_for_framework(graph, root, file, framework, warnings, seen);
        }
        no_mistakes_core::tests::push_edge_warning(
            graph, root, current, parent, *kind, warnings, seen,
        );
        current = parent;
    }
    if let Some(file) = current.as_file() {
        push_resource_diagnostics_for_framework(graph, root, file, framework, warnings, seen);
    }
}
