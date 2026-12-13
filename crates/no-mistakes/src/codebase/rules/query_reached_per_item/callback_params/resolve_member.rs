use super::super::{CheckFactMap, DepGraph};
use super::resolve::{resolve_arg, ResolveContext};
use super::value_proof::CallbackValue;
use super::{usable_ts, ArgOutcome};
use crate::codebase::dependencies::extract::{
    ImportKind, ImportedBinding, ImportedBindingKind, ValueExpression,
};
use crate::codebase::dependencies::graph::ImportTarget;
use crate::codebase::ts_source::facts::TsFileFacts;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(super) fn has_receiver_mutation(ts: &TsFileFacts, name: &str, scope: Option<usize>) -> bool {
    let sid = scope.unwrap_or(0);
    ts.value_flow
        .receiver_mutations
        .as_ref()
        .is_some_and(|s| s.get(&sid).is_some_and(|m| m.contains_key(name)))
        || ts
            .value_flow
            .possible_receiver_mutations
            .as_ref()
            .is_some_and(|s| s.get(&sid).is_some_and(|m| m.contains_key(name)))
        || ts
            .value_flow
            .replacements
            .as_ref()
            .is_some_and(|r| r.writes.iter().any(|w| w.receiver == name))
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
    depth: u8,
) -> Option<(PathBuf, String)> {
    if depth >= 4 {
        return None;
    }
    let ts = usable_ts(facts, file)?;
    if let Some((namespace, member)) = export_name.split_once('.') {
        let binding = ts
            .exported_bindings
            .iter()
            .find(|binding| binding.exported == namespace && binding.local == "*")?;
        let next = static_import_file(graph, file, binding.specifier.as_deref()?)?;
        return resolve_exported_value(graph, facts, next, member, depth + 1);
    }
    if let Some(binding) = ts
        .exported_bindings
        .iter()
        .find(|b| b.exported == export_name)
    {
        if let Some(spec) = &binding.specifier {
            if binding.local == "*" {
                return None;
            }
            let next = static_import_file(graph, file, spec)?;
            return resolve_exported_value(graph, facts, next, &binding.local, depth + 1);
        }
        if let Some(imp) = ts.imported_bindings.iter().find(|imp| {
            !imp.is_type_only
                && imp.kind != ImportedBindingKind::Namespace
                && imp.local == binding.local
        }) {
            let next = static_import_file(graph, file, &imp.specifier)?;
            let next_export = match imp.kind {
                ImportedBindingKind::Named => imp.imported.as_str(),
                ImportedBindingKind::Default => "default",
                ImportedBindingKind::Namespace => return None,
            };
            return resolve_exported_value(graph, facts, next, next_export, depth + 1);
        }
        return Some((file.to_path_buf(), binding.local.clone()));
    }
    if export_name == "default" {
        return None;
    }
    let mut found = None;
    for spec in &ts.star_reexport_specifiers {
        let Some(next) = static_import_file(graph, file, spec) else {
            continue;
        };
        let Some(target) = resolve_exported_value(graph, facts, next, export_name, depth + 1)
        else {
            continue;
        };
        if found.as_ref().is_some_and(|prev| prev != &target) {
            return None;
        }
        found = Some(target);
    }
    found
}

pub(super) fn collect_mutated_exported_objects(
    graph: &DepGraph,
    facts: &CheckFactMap,
) -> BTreeSet<(PathBuf, String)> {
    let mut mutated = BTreeSet::new();
    for file in facts.graph_file_universe() {
        let Some(ts) = usable_ts(facts, file) else {
            continue;
        };
        let vf = &ts.value_flow;
        if vf.receiver_mutations.is_none()
            && vf.possible_receiver_mutations.is_none()
            && vf.replacements.is_none()
        {
            continue;
        }
        for imp in &ts.imported_bindings {
            if imp.is_type_only
                || imp.kind == ImportedBindingKind::Namespace
                || !has_receiver_mutation(ts, &imp.local, Some(0))
            {
                continue;
            }
            let Some(target) = static_import_file(graph, file, &imp.specifier) else {
                continue;
            };
            let root = match imp.kind {
                ImportedBindingKind::Named => imp.imported.as_str(),
                ImportedBindingKind::Default => "default",
                ImportedBindingKind::Namespace => continue,
            };
            if let Some(canon) = resolve_exported_value(graph, facts, target, root, 0) {
                mutated.insert(canon);
            }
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
    let (root_export, tail) = match binding.kind {
        ImportedBindingKind::Named => (binding.imported.as_str(), members),
        ImportedBindingKind::Default => ("default", members),
        ImportedBindingKind::Namespace => match members.split_first() {
            Some((first, rest)) if !rest.is_empty() => (*first, rest),
            _ => return None,
        },
    };
    let (def_file, local_name) =
        resolve_exported_value(ctx.graph, ctx.facts, target_file, root_export, 0)?;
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
