//! Choices that the code names: local functions, imports and globals.
use super::super::super::config::{exempt, sink};
use super::super::resolve_member::resolve_exported_value;
use super::super::{exact_local_callable, local_callable_node};
use super::import::{import_of, import_value, Import};
use super::judge::{judge_value, push_node, Origin};
use super::member::MemberMode;
use super::{bound::declared_value, passed, Choices, TableScope};
use no_mistakes_core::codebase::dependencies::extract::{ImportKind, ValueExpression};
use no_mistakes_core::codebase::dependencies::graph::ImportTarget;

pub(super) fn judge_named(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    name: &str,
    binding: Option<usize>,
    mode: MemberMode,
    out: &mut Choices,
) {
    if exempt(scope.effect, name) {
        return;
    }
    if sink(scope.effect, name).is_some() {
        out.sink.get_or_insert_with(|| name.to_string());
        return;
    }
    if let Some(import) = import_of(origin, name, binding) {
        // The whole module of an ESM import cannot be called.
        if import.export.is_some() || import.kind == ImportKind::Require {
            judge_import(scope, origin, &import, name, out);
        }
        return;
    }
    let Some(binding) = binding else {
        // An unshadowed global is a function of the platform.
        out.unread |= name == "this";
        return;
    };
    let own = ValueExpression::Named {
        name: name.to_string(),
        scope: Some(binding),
        offset: 0,
        context: None,
    };
    if passed::record(scope, origin, &own, mode, out) {
        return;
    }
    if super::changed::is_changed(scope, origin, name, binding) {
        out.unread = true;
        return;
    }
    if let Some(id) = exact_local_callable(origin.ts, name, binding) {
        match local_callable_node(origin.ts, origin.file, id) {
            Some(node) => push_node(scope, node, out),
            None => out.unread = true,
        }
        return;
    }
    match declared_value(scope, origin, name, binding).zip(origin.deeper()) {
        Some((value, origin)) => judge_value(scope, origin, value, mode, out),
        None => out.unread = true,
    }
}

/// `text.pad` where `text` is an import. True when the import decided it.
pub(super) fn judge_import_member(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    table: &ValueExpression,
    key: &str,
    out: &mut Choices,
) -> bool {
    let Some(object) = import_value(scope, origin, table) else {
        return false;
    };
    let whole = object.export.is_none();
    let import = object.member(key);
    let label = match table {
        ValueExpression::Named { name, .. } => format!("{name}.{key}"),
        _ => key.to_string(),
    };
    if whole || is_target(scope, &import) {
        judge_import(scope, origin, &import, &label, out);
        return true;
    }
    false
}

/// `require("./format")` as a function.
pub(super) fn judge_module(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    import: Import<'_>,
    out: &mut Choices,
) {
    let label = import.specifier;
    judge_import(scope, origin, &import, label, out);
}

fn is_target(scope: &TableScope<'_>, import: &Import<'_>) -> bool {
    scope
        .sinks
        .matches_target(import.specifier, export_of(import))
}

fn export_of<'i>(import: &'i Import<'_>) -> &'i str {
    import.export.as_deref().unwrap_or("default")
}

/// An export under its own name, judged as a call of that import.
fn judge_import(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    import: &Import<'_>,
    label: &str,
    out: &mut Choices,
) {
    if is_target(scope, import) {
        out.sink.get_or_insert_with(|| label.to_string());
        return;
    }
    let file = match import.target(scope, origin.file) {
        // The name of a package export is known, and it is no configured sink.
        Some(ImportTarget::External) => return,
        Some(ImportTarget::File(file)) => file.as_path(),
        _ => {
            out.unread = true;
            return;
        }
    };
    let export = export_of(import);
    let nodes = scope.graph.resolve_exported_callable_root(file, export);
    if let Some(nodes) = nodes.filter(|nodes| !nodes.is_empty()) {
        for node in nodes {
            push_node(scope, node, out);
        }
        return;
    }
    let Some((file, local)) = resolve_exported_value(scope.graph, scope.facts, file, export, 0)
    else {
        out.unread = true;
        return;
    };
    match origin.in_file(scope, &file) {
        Some(origin) => judge_named(scope, origin, &local, Some(0), MemberMode::TableValue, out),
        None => out.unread = true,
    }
}
