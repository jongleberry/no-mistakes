use super::{
    push_resource_diagnostics, DepGraph, EdgeKind, HashSet, NodeId, Path, Warning, WarningKey,
};

/// Follow the same edges as a detailed reason without allocating display paths.
pub(in crate::tests) fn collect_path_warnings<'a>(
    graph: &DepGraph,
    root: &Path,
    mut current: &'a NodeId,
    path: impl Iterator<Item = &'a (NodeId, EdgeKind)>,
    warnings: &mut Vec<Warning>,
    seen: &mut HashSet<WarningKey>,
) {
    for (parent, kind) in path {
        if let Some(file) = current.as_file() {
            push_resource_diagnostics(graph, root, file, warnings, seen);
        }
        crate::tests::push_edge_warning(root, current, parent, *kind, warnings, seen);
        current = parent;
    }
    if let Some(file) = current.as_file() {
        push_resource_diagnostics(graph, root, file, warnings, seen);
    }
}
