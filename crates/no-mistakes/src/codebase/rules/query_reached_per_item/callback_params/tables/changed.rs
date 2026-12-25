//! Writes that can put another function on an object.
use super::super::resolve_member::{has_receiver_mutation, resolve_exported_value, MutatedExports};
use super::super::super::DepGraph;
use super::super::{is_reassigned_local, usable_ts, CheckFactMap};
use super::judge::Origin;
use super::TableScope;
use crate::codebase::dependencies::extract::{ValueExpression, ValueMutationHistory};
use crate::codebase::ts_source::facts::TsFileFacts;
use std::path::Path;

/// Some code writes to the binding or to a member of its value.
pub(super) fn is_changed(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    name: &str,
    binding: usize,
) -> bool {
    let exported = &scope.index.mutated_exports;
    let key = (origin.file.to_path_buf(), name.to_string());
    (binding == 0
        && (exported.changed.contains(&key) || exported.namespace_changed.contains(&key)))
        || is_reassigned_local(origin.ts, name, binding)
        || has_receiver_mutation(origin.ts, name, Some(binding))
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

/// Some code writes to `name.<key>` (or a dynamic key on `name`).
pub(super) fn has_member_mutation(ts: &TsFileFacts, name: &str, binding: usize, key: &str) -> bool {
    histories(ts, name, binding).any(|history| {
        history.members.contains_key(key)
            || history.dynamic.is_some()
            || assigned_touches(history, Some(key))
    }) || has_builtin_mutator_call_path(ts, name, binding, &[Some(key)])
}

pub(in super::super) fn has_any_builtin_mutator(ts: &TsFileFacts, name: &str, binding: usize) -> bool {
    ts.value_flow
        .calls
        .iter()
        .any(|call| builtin_mutator_target_path(call, name, binding).is_some())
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

fn record_namespace_mutations(
    graph: &DepGraph,
    facts: &CheckFactMap,
    ts: &TsFileFacts,
    target: &Path,
    local: &str,
    mutated: &mut MutatedExports,
) {
    let mut names = std::collections::BTreeSet::new();
    let mut dynamic_paths: Vec<ExtendedWrite> = Vec::new();
    for history in histories(ts, local, 0) {
        names.extend(history.members.keys().cloned());
        if let Some(own) = history.assigned.as_deref() {
            names.extend(own.members.keys().cloned());
            if history.has_non_data_assignment && own.dynamic.is_some() {
                dynamic_paths.push((Vec::new(), None));
            }
        }
        if let Some(child) = history.dynamic.as_deref() {
            collect_extended_paths(child, &mut Vec::new(), &mut dynamic_paths);
        }
    }
    let builtins: Vec<_> = builtin_mutator_writes(ts, local, 0).collect();
    for (target, key) in &builtins {
        match (target.first().map(Option::as_deref), key.as_deref()) {
            (Some(Some(member)), _) | (None, Some(member)) => {
                names.insert(member.to_string());
            }
            (None, None) => dynamic_paths.push((Vec::new(), None)),
            (Some(None), _) => dynamic_paths.push((target[1..].to_vec(), key.clone())),
        }
    }
    if !dynamic_paths.is_empty() {
        if let Some(target_ts) = usable_ts(facts, target) {
            names.extend(target_ts.exported_bindings.iter().map(|b| b.exported.clone()));
        }
    }
    for member in names {
        let Some(canon) = resolve_exported_value(graph, facts, target, &member, 0) else {
            continue;
        };
        let mut paths: Vec<ExtendedWrite> = Vec::new();
        for history in histories(ts, local, 0) {
            if let Some(child) = history.members.get(&member) {
                collect_extended_paths(child, &mut Vec::new(), &mut paths);
            }
            if history.has_non_data_assignment && assigned_touches(history, Some(&member)) {
                paths.push((Vec::new(), None));
            }
        }
        paths.extend(dynamic_paths.iter().cloned());
        for (target, key) in &builtins {
            if target.first().and_then(Option::as_deref) == Some(member.as_str()) {
                paths.push((target[1..].to_vec(), key.clone()));
            } else if target.is_empty() && key.as_deref() == Some(member.as_str()) {
                paths.push((Vec::new(), None));
            }
        }
        if !paths.is_empty() {
            mutated.namespace_changed.insert(canon.clone());
            mutated.extended.entry(canon).or_default().extend(paths);
        }
    }
}

fn extends_path(ts: &TsFileFacts, name: &str, binding: usize, path: &[Option<&str>]) -> bool {
    histories(ts, name, binding).any(|history| history_extends_path(history, path))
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

fn history_extends_path(history: &ValueMutationHistory, path: &[Option<&str>]) -> bool {
    let Some((first, rest)) = path.split_first() else {
        return history.has_non_data_assignment;
    };
    if history.has_non_data_assignment && assigned_touches(history, *first) {
        return true;
    }
    if history
        .dynamic
        .as_deref()
        .is_some_and(|child| history_extends_path(child, rest))
    {
        return true;
    }
    match first {
        Some(key) => history
            .members
            .get(*key)
            .is_some_and(|child| history_extends_path(child, rest)),
        None => history
            .members
            .values()
            .any(|child| history_extends_path(child, rest)),
    }
}

include!("changed_mutators.rs");
