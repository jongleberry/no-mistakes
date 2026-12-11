use super::super::config::sink;
use super::resolve::ResolveContext;
use super::ArgOutcome;
use crate::codebase::dependencies::extract::ImportedBinding;
use crate::codebase::dependencies::graph::ImportTarget;
use crate::codebase::ts_source::facts::TsFileFacts;

pub(super) fn find_import_binding<'a>(ts: &'a TsFileFacts, name: &str) -> Option<&'a ImportedBinding> {
    ts.imported_bindings
        .iter()
        .find(|binding| !binding.is_type_only && binding.local == name)
}

pub(super) fn check_imported(
    ctx: &ResolveContext<'_>,
    display: &str,
    specifier: &str,
    export_path: &str,
    out: &mut ArgOutcome,
) -> bool {
    let direct = if ctx.sinks.matches_target(specifier, export_path) {
        Some(false)
    } else {
        sink(ctx.effect, display)
    };
    if let Some(tx) = direct {
        out.merge_direct(display, tx);
    }
    let Some(ImportTarget::File(target_file)) = ctx.graph.import_target(ctx.file, specifier) else {
        return direct.is_some();
    };
    let Some(nodes) = ctx.graph.resolve_exported_callable_root(target_file, export_path) else {
        return direct.is_some();
    };
    let mut matched = direct.is_some();
    for node in nodes {
        matched = true;
        if ctx.sinks.contains_node(&node) {
            out.merge_direct(display, false);
        } else {
            out.push_node(ctx.excluded, node);
        }
    }
    matched
}
