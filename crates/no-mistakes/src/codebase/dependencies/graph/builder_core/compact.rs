{
let mut callable_nodes_by_file: FxHashMap<Arc<Path>, std::ops::Range<usize>> = fx_map();
let mut run_start = 0usize;
while run_start < callable_nodes.len() {
    let file = match &callable_nodes[run_start] {
        NodeId::Symbol { file, .. } => file,
        _ => unreachable!("non-symbol nodes retained"),
    };
    let mut run_end = run_start + 1;
    while run_end < callable_nodes.len() {
        match &callable_nodes[run_end] {
            NodeId::Symbol { file: next, .. } if next == file => run_end += 1,
            _ => break,
        }
    }
    callable_nodes_by_file.insert(file.clone_arc(), run_start..run_end);
    run_start = run_end;
}
callable_nodes_by_file.shrink_to_fit();
let callable_nodes = callable_nodes.into_boxed_slice();
// Offset-based occurrence lookups require callbacks and direct calls in source order.
sort_resolved_call_sites(&mut resolved_call_sites);
for site in &mut resolved_call_sites {
    site.shrink_extras();
}
resolved_call_sites.shrink_to_fit();
for exports in callable_export_resolutions.values_mut() {
    exports.shrink_to_fit();
}
callable_export_resolutions.shrink_to_fit();
for entry in call_execution.values_mut() {
    entry.modules.shrink_to_fit();
    entry.defaults.shrink_to_fit();
    entry.skipped_bindings.shrink_to_fit();
    entry.replaced_callers.shrink_to_fit();
}
call_execution.shrink_to_fit();
let mut import_targets = import_targets;
for targets in import_targets.values_mut() {
    targets.shrink_to_fit();
}
import_targets.shrink_to_fit();
(callable_nodes, callable_nodes_by_file, import_targets)
}
