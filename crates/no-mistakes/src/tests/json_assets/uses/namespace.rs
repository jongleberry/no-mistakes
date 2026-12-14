use super::{
    module_may_expose_reader, DepGraph, HashSet, JsonKeyUseIndex, JsonKeyUses, NodeId, Path,
    PathBuf,
};

pub(super) fn uncertain_namespace(
    graph: &DepGraph,
    index: &JsonKeyUseIndex,
    asset: &Path,
    file: &Path,
    uses: &JsonKeyUses,
    reachable: &mut Option<HashSet<PathBuf>>,
) -> bool {
    if graph
        .injected_targets(file)
        .iter()
        .any(|target| module_may_expose_reader(graph, index, asset, target))
    {
        return true;
    }
    let mut unresolved = uses.dynamic_loader;
    for source in &uses.opaque_modules {
        if let Some(target) = graph.resolved_import_file(file, source) {
            if module_may_expose_reader(graph, index, asset, target) {
                return true;
            }
        } else {
            unresolved |= !graph.is_external_node_builtin(file, source);
        }
    }
    for source in &uses.resolved_paths {
        if let Some(target) = graph.resolved_import_file(file, source) {
            if target == asset {
                return true;
            }
        } else {
            unresolved |= !graph.is_external_node_builtin(file, source);
        }
    }
    // An injected loader or runtime alias can use a spelling missing from
    // the graph. Check reachability only once per affected catalog.
    unresolved
        && reachable
            .get_or_insert_with(|| {
                graph
                    .dependents_of(&[NodeId::file(asset)], None, None)
                    .into_iter()
                    .filter_map(|entry| entry.node.as_file().map(Path::to_path_buf))
                    .collect()
            })
            .contains(file)
}
