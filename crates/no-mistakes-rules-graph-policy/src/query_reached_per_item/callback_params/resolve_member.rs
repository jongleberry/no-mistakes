use super::super::{CheckFactMap, DepGraph};
use super::export_lookup::{lookup_exported_binding, ExportLookup};
use super::resolve::{resolve_arg, ResolveContext};
use super::tables::{
    has_any_builtin_mutator, matches_path, record_export_mutations, ExtendedWrite,
};
use super::value_proof::CallbackValue;
use super::{usable_ts, ArgOutcome};
use no_mistakes_core::codebase::dependencies::extract::{
    ImportKind, ImportedBinding, ImportedBindingKind, ValueExpression,
};
use no_mistakes_core::codebase::dependencies::graph::ImportTarget;
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) fn has_receiver_mutation(ts: &TsFileFacts, name: &str, scope: Option<usize>) -> bool {
    let sid = scope.unwrap_or(0);
    let vf = &ts.value_flow;
    [&vf.receiver_mutations, &vf.possible_receiver_mutations]
        .into_iter()
        .any(|m| {
            m.as_ref()
                .is_some_and(|s| s.get(&sid).is_some_and(|m| m.contains_key(name)))
        })
        || vf
            .replacements
            .as_ref()
            .is_some_and(|r| r.writes.iter().any(|w| w.receiver == name))
        || scope.is_some_and(|s| super::value_proof::has_builtin_mutator_call(ts, name, s))
}

pub(super) fn static_import_file<'a>(
    graph: &'a DepGraph,
    file: &Path,
    specifier: &str,
) -> Option<&'a Path> {
    match graph.import_target_for_kind(file, specifier, ImportKind::Static) {
        Some(ImportTarget::File(path)) => Some(path.as_path()),
        _ => None,
    }
}

pub(super) fn resolve_exported_value(
    graph: &DepGraph,
    facts: &CheckFactMap,
    file: &Path,
    export_name: &str,
    _depth: u8,
) -> Option<(PathBuf, String)> {
    let mut current_file = file.to_path_buf();
    let mut segments = export_name.split('.').peekable();
    while let Some(segment) = segments.next() {
        match lookup_exported_binding(graph, facts, &current_file, segment, 0) {
            ExportLookup::Namespace(next) if segments.peek().is_some() => {
                current_file = next;
            }
            ExportLookup::Target(def_file, local) if segments.peek().is_none() => {
                return Some((def_file, local));
            }
            _ => return None,
        }
    }
    None
}

/// Exported objects that a file which imports them writes to.
#[derive(Default)]
pub(super) struct MutatedExports {
    pub changed: BTreeSet<(PathBuf, String)>,
    /// Write paths on an export that may add a function (`[]` for the object itself).
    pub extended: BTreeMap<(PathBuf, String), Vec<ExtendedWrite>>,
}

impl MutatedExports {
    pub(super) fn is_extended(&self, file: &Path, name: &str, path: &[Option<&str>]) -> bool {
        self.extended
            .get(&(file.to_path_buf(), name.to_string()))
            .is_some_and(|paths| {
                paths
                    .iter()
                    .any(|(t, k)| matches_path(t, k.as_deref(), path))
            })
    }
}

pub(super) fn collect_mutated_exports(graph: &DepGraph, facts: &CheckFactMap) -> MutatedExports {
    let mut mutated = MutatedExports::default();
    for file in facts.graph_file_universe() {
        let Some(ts) = usable_ts(facts, file) else {
            continue;
        };
        let vf = &ts.value_flow;
        if vf.receiver_mutations.is_none()
            && vf.possible_receiver_mutations.is_none()
            && vf.replacements.is_none()
            && vf.calls.is_empty()
        {
            continue;
        }
        let eq = ts
            .table_calls
            .import_equals
            .iter()
            .map(|(local, spec)| (local.as_str(), spec.as_str(), None, ImportKind::Require));
        let loaded = ts
            .imported_bindings
            .iter()
            .map(|imp| (imp, ImportKind::Static))
            .chain(
                vf.commonjs_imported_bindings
                    .iter()
                    .map(|imp| (imp, ImportKind::Require)),
            )
            .filter(|(imp, _)| !imp.is_type_only)
            .map(|(imp, kind)| {
                let root = match imp.kind {
                    ImportedBindingKind::Named => Some(imp.imported.as_str()),
                    ImportedBindingKind::Default => Some("default"),
                    ImportedBindingKind::Namespace => None,
                };
                (imp.local.as_str(), imp.specifier.as_str(), root, kind)
            });
        for (local, spec, root, kind) in loaded.chain(eq) {
            if !has_receiver_mutation(ts, local, Some(0)) && !has_any_builtin_mutator(ts, local, 0)
            {
                continue;
            }
            let Some(ImportTarget::File(target)) = graph.import_target_for_kind(file, spec, kind)
            else {
                continue;
            };
            record_export_mutations(graph, facts, ts, target, local, root, &mut mutated);
        }
    }
    mutated
}

pub(super) fn resolve_exported_object_member(
    ctx: &ResolveContext<'_>,
    binding: &ImportedBinding,
    members: &[&str],
    out: &mut ArgOutcome,
) -> Option<CallbackValue> {
    let target_file = static_import_file(ctx.graph, ctx.file, &binding.specifier)?;
    let mut current_file = target_file.to_path_buf();
    let (mut root_export, mut tail) = match binding.kind {
        ImportedBindingKind::Named => (binding.imported.as_str(), members),
        ImportedBindingKind::Default => ("default", members),
        ImportedBindingKind::Namespace => match members.split_first() {
            Some((first, rest)) if !rest.is_empty() => (*first, rest),
            _ => return None,
        },
    };
    let (def_file, local_name) = loop {
        match lookup_exported_binding(ctx.graph, ctx.facts, &current_file, root_export, 0) {
            ExportLookup::Namespace(next) => {
                let (first, rest) = tail.split_first()?;
                if rest.is_empty() {
                    return None;
                }
                current_file = next;
                root_export = first;
                tail = rest;
            }
            ExportLookup::Target(def_file, local_name) => break (def_file, local_name),
            ExportLookup::Missing | ExportLookup::Ambiguous => return None,
        }
    };
    let def_ts = usable_ts(ctx.facts, &def_file)?;
    if ctx
        .mutated_exported_objects
        .contains(&(def_file.clone(), local_name.clone()))
        || has_receiver_mutation(def_ts, &local_name, Some(0))
    {
        return None;
    }
    let value_binding = def_ts
        .value_flow
        .bindings
        .iter()
        .find(|b| b.scope == 0 && b.name == local_name && b.invalidated_at.is_none())?;
    let mut current = &value_binding.value;
    for seg in tail {
        match current {
            ValueExpression::Object(props, _) | ValueExpression::OpenObject(props, _, _) => {
                current = props.get(*seg)?;
            }
            _ => return None,
        }
    }
    let next_ctx = ResolveContext {
        ts: def_ts,
        file: &def_file,
        depth: ctx.depth + 1,
        ..*ctx
    };
    Some(resolve_arg(&next_ctx, current, out))
}
