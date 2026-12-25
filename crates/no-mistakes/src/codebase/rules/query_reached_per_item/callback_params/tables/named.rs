//! Choices that the code names: local functions, imports and globals.
use super::super::super::config::{exempt, sink};
use super::super::resolve_import::find_import_binding;
use super::super::resolve_member::resolve_exported_value;
use super::super::{exact_local_callable, is_reassigned_local, local_callable_node};
use super::judge::{judge_value, push_node, Origin};
use super::{bound::bound_value, Choices, TableScope};
use crate::codebase::dependencies::extract::{
    ImportKind, ImportedBinding, ImportedBindingKind, ValueExpression,
};
use crate::codebase::dependencies::graph::ImportTarget;
use std::path::Path;

pub(super) fn judge_named(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    name: &str,
    binding: Option<usize>,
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
        if let Some(export) = exported_name(import) {
            judge_import(scope, origin, &import.specifier, export, name, out);
        }
        return;
    }
    let Some(binding) = binding else {
        // An unshadowed global is a function of the platform.
        out.unread |= name == "this";
        return;
    };
    if is_reassigned_local(origin.ts, name, binding) {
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
    match bound_value(origin, name, binding).zip(origin.deeper()) {
        Some((value, origin)) => judge_value(scope, origin, value, out),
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
    let ValueExpression::Named {
        name,
        scope: binding,
        ..
    } = table
    else {
        return false;
    };
    let Some(import) = import_of(origin, name, *binding) else {
        return false;
    };
    let path =
        exported_name(import).map_or_else(|| key.to_string(), |root| format!("{root}.{key}"));
    if scope.sinks.matches_target(&import.specifier, &path) {
        out.sink.get_or_insert_with(|| format!("{name}.{key}"));
        return true;
    }
    if import.kind == ImportedBindingKind::Namespace {
        judge_import(scope, origin, &import.specifier, key, key, out);
        return true;
    }
    false
}

/// An export under its own name, judged as a call of that import.
pub(super) fn judge_import(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    specifier: &str,
    export: &str,
    label: &str,
    out: &mut Choices,
) {
    if scope.sinks.matches_target(specifier, export) {
        out.sink.get_or_insert_with(|| label.to_string());
        return;
    }
    // The name of a package export is known, and it is no configured sink.
    let Some(file) = imported_file(scope, origin.file, specifier) else {
        return;
    };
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
        Some(origin) => judge_named(scope, origin, &local, Some(0), out),
        None => out.unread = true,
    }
}

/// A package's own object, from a module that no effect names. Its members are
/// functions of the package, so they cannot be a configured sink.
pub(super) fn is_foreign(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    table: &ValueExpression,
) -> bool {
    match table {
        ValueExpression::Named {
            name,
            scope: binding,
            ..
        } => match import_of(origin, name, *binding) {
            Some(import) => {
                imported_file(scope, origin.file, &import.specifier).is_none()
                    && !names_module(scope, &import.specifier)
            }
            None => {
                binding.is_none()
                    && !matches!(
                        name.as_str(),
                        "this" | "globalThis" | "window" | "self" | "global"
                    )
            }
        },
        ValueExpression::Member(base, _) | ValueExpression::OpaqueMember(base) => {
            is_foreign(scope, origin, base)
        }
        _ => false,
    }
}

fn names_module(scope: &TableScope<'_>, specifier: &str) -> bool {
    let effect = scope.effect;
    effect
        .targets
        .iter()
        .chain(&effect.returned_executors)
        .chain(&effect.typed_executors)
        .any(|target| target.module == specifier)
        || effect
            .returned_members
            .iter()
            .any(|member| member.module == specifier)
}

pub(super) fn import_of<'a>(
    origin: Origin<'a>,
    name: &str,
    binding: Option<usize>,
) -> Option<&'a ImportedBinding> {
    matches!(binding, None | Some(0))
        .then(|| find_import_binding(origin.ts, name))
        .flatten()
}

fn exported_name(import: &ImportedBinding) -> Option<&str> {
    match import.kind {
        ImportedBindingKind::Named => Some(&import.imported),
        ImportedBindingKind::Default => Some("default"),
        ImportedBindingKind::Namespace => None,
    }
}

pub(super) fn imported_file<'a>(
    scope: &TableScope<'a>,
    importer: &Path,
    specifier: &str,
) -> Option<&'a Path> {
    match scope
        .graph
        .import_target_for_kind(importer, specifier, ImportKind::Static)
    {
        Some(ImportTarget::File(file)) => Some(file.as_path()),
        _ => None,
    }
}
