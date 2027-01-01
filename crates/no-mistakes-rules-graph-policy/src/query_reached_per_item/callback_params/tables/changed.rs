//! Writes that can put another function on an object.
use super::super::super::DepGraph;
use super::super::resolve_member::{resolve_exported_value, MutatedExports};
use super::super::{usable_ts, CheckFactMap};
use super::judge::Origin;
use super::TableScope;
use no_mistakes_core::codebase::dependencies::extract::{ValueExpression, ValueMutationHistory};
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use std::path::Path;

/// Some code writes to the binding or puts a non-data value on a member of it.
pub(super) fn is_changed(scope: &TableScope<'_>, origin: Origin<'_>, name: &str, b: usize) -> bool {
    let key = (origin.file.to_path_buf(), name.to_string());
    (b == 0 && scope.index.mutated_exports.extended.contains_key(&key))
        || is_binding_reassigned(origin.ts, name, b)
        || has_non_data_mutation(origin.ts, name, b)
}

/// True when the binding itself is reassigned (member writes on a `const`
/// are judged by `has_non_data_mutation` instead of `invalidated_at`).
pub(super) fn is_binding_reassigned(ts: &TsFileFacts, name: &str, scope: usize) -> bool {
    is_reassigned_binding(ts, name, scope, false)
}

pub(in super::super) fn is_reassigned_binding(
    ts: &TsFileFacts,
    name: &str,
    scope: usize,
    include_const_invalidated: bool,
) -> bool {
    if ts.value_flow.bindings.iter().any(|b| {
        b.scope == scope
            && b.name == name
            && (include_const_invalidated || !b.immutable)
            && b.invalidated_at.is_some()
    }) {
        return true;
    }
    let declared_at = ts
        .callable_binding_declared_at
        .iter()
        .find(|(s, n, _)| *s == scope && n == name)
        .map(|(_, _, at)| *at)
        .or_else(|| {
            ts.value_flow
                .bindings
                .iter()
                .find(|b| b.scope == scope && b.name == name)
                .map(|b| b.declared_at)
        });
    ts.value_flow.identifier_writes.iter().any(|w| {
        w.scope == scope
            && w.name == name
            && w.members.is_empty()
            && declared_at.is_none_or(|d| w.at > d)
    })
}

/// Some code gives the object of a package another member along or at `path`,
/// as `app.item = run` does for `[]` or `app.locals.item = run` for `["locals"]`.
pub(super) fn is_extended(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    name: &str,
    binding: usize,
    path: &[Option<&str>],
) -> bool {
    let exported = &scope.index.mutated_exports;
    (binding == 0 && exported.is_extended(origin.file, name, path))
        || extends_path(origin.ts, name, binding, path)
}

/// Some code writes a value that may hold a function on `name` or below it.
pub(super) fn has_non_data_mutation(ts: &TsFileFacts, name: &str, binding: usize) -> bool {
    histories(ts, name, binding).any(history_contains_non_data)
        || builtin_mutator_writes(ts, name, binding).next().is_some()
}

/// Some code writes a value that may hold a function at or below `name.<key>`.
pub(super) fn has_member_mutation(ts: &TsFileFacts, name: &str, binding: usize, key: &str) -> bool {
    histories(ts, name, binding).any(|history| {
        (history.has_non_data_assignment && assigned_touches(history, Some(key)))
            || history
                .members
                .get(key)
                .is_some_and(history_contains_non_data)
            || history
                .dynamic
                .as_deref()
                .is_some_and(history_contains_non_data)
    }) || builtin_mutator_writes(ts, name, binding).any(|(target, written)| {
        match target.first().map(Option::as_deref) {
            None => written.as_deref().is_none_or(|k| k == key),
            Some(None) => true,
            Some(Some(first)) => first == key,
        }
    })
}

pub(in super::super) fn has_any_builtin_mutator(
    ts: &TsFileFacts,
    name: &str,
    binding: usize,
) -> bool {
    ts.value_flow
        .calls
        .iter()
        .any(|call| builtin_mutator_target_path(ts, call, name, binding).is_some())
        || builtin_mutator_writes(ts, name, binding).next().is_some()
}

pub(in super::super) fn record_export_mutations(
    graph: &DepGraph,
    facts: &CheckFactMap,
    ts: &TsFileFacts,
    target: &Path,
    local: &str,
    root: Option<&str>,
    mutated: &mut MutatedExports,
) {
    let Some(export) = root else {
        record_namespace_mutations(graph, facts, ts, target, local, mutated);
        return;
    };
    let Some(canon) = resolve_exported_value(graph, facts, target, export, 0) else {
        return;
    };
    mutated.changed.insert(canon.clone());
    let mut paths = Vec::new();
    for history in histories(ts, local, 0) {
        collect_extended_paths(history, &mut Vec::new(), &mut paths);
    }
    paths.extend(builtin_mutator_writes(ts, local, 0));
    if !paths.is_empty() {
        mutated.extended.entry(canon).or_default().extend(paths);
    }
}

fn extends_path(ts: &TsFileFacts, name: &str, binding: usize, path: &[Option<&str>]) -> bool {
    histories(ts, name, binding).any(|history| history_extends(history, path, None))
        || has_builtin_mutator_call_path(ts, name, binding, path)
}

fn histories<'a>(
    ts: &'a TsFileFacts,
    name: &'a str,
    binding: usize,
) -> impl Iterator<Item = &'a ValueMutationHistory> {
    let flow = &ts.value_flow;
    [&flow.receiver_mutations, &flow.possible_receiver_mutations]
        .into_iter()
        .flatten()
        .filter_map(move |objects| objects.get(&binding)?.get(name).map(AsRef::as_ref))
}

fn history_contains_non_data(history: &ValueMutationHistory) -> bool {
    history.has_non_data_assignment
        || history.members.values().any(history_contains_non_data)
        || history
            .dynamic
            .as_deref()
            .is_some_and(history_contains_non_data)
}

fn history_extends(
    history: &ValueMutationHistory,
    path: &[Option<&str>],
    leaf: Option<&str>,
) -> bool {
    let Some((first, rest)) = path.split_first() else {
        return history.has_non_data_assignment
            && leaf.is_none_or(|member| assigned_touches(history, Some(member)));
    };
    if history.has_non_data_assignment && assigned_touches(history, *first) {
        return true;
    }
    if history
        .dynamic
        .as_deref()
        .is_some_and(|child| history_extends(child, rest, leaf))
    {
        return true;
    }
    match first {
        Some(key) => history
            .members
            .get(*key)
            .is_some_and(|child| history_extends(child, rest, leaf)),
        None => history
            .members
            .values()
            .any(|child| history_extends(child, rest, leaf)),
    }
}

include!("changed_mutators.rs");
include!("changed_namespace.rs");
