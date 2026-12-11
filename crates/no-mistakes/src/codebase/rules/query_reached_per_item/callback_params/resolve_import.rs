use super::super::config::{sink, Sinks};
use super::resolve::ResolveContext;
use super::resolve_member::{
    has_receiver_mutation, resolve_exported_object_member, resolve_exported_value,
};
use super::value_proof::CallbackValue;
use super::{exact_local_callable, is_reassigned_local, usable_ts, ArgOutcome};
use crate::codebase::dependencies::extract::{
    ImportedBinding, ImportedBindingKind, ValueExpression,
};
use crate::codebase::dependencies::graph::{ImportTarget, NodeId};
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::config::v2::NoMistakesConfig;
use crate::fx::{FxHashMap, FxHashSet};

type ImportSelectors<'a> = FxHashMap<&'a str, FxHashSet<&'a str>>;

#[derive(Clone, Copy)]
pub(in super::super) struct CallbackSinks<'a> {
    pub current: &'a Sinks<'a>,
    pub known_imports: &'a ImportSelectors<'a>,
}

pub(in super::super) fn known_imports<'a>(
    config: &'a NoMistakesConfig,
    effects: &[String],
) -> ImportSelectors<'a> {
    let mut selectors = ImportSelectors::default();
    for target in effects
        .iter()
        .flat_map(|kind| &config.effects[kind].targets)
    {
        selectors
            .entry(&target.module)
            .or_default()
            .insert(&target.export);
    }
    selectors
}

fn find_import_binding<'a>(ts: &'a TsFileFacts, name: &str) -> Option<&'a ImportedBinding> {
    ts.imported_bindings
        .iter()
        .find(|binding| !binding.is_type_only && binding.local == name)
}

pub(super) fn named_import<'a>(
    ts: &'a TsFileFacts,
    name: &str,
    scope: Option<usize>,
) -> Option<(&'a str, &'a str)> {
    if !matches!(scope, None | Some(0)) {
        return None;
    }
    let binding = find_import_binding(ts, name)?;
    let export = match binding.kind {
        ImportedBindingKind::Named => binding.imported.as_str(),
        ImportedBindingKind::Default => "default",
        ImportedBindingKind::Namespace => return None,
    };
    Some((&binding.specifier, export))
}

pub(super) enum ImportOutcome {
    Unresolved,
    Declared,
    Callable,
}

fn callable_import_nodes(
    ctx: &ResolveContext<'_>,
    specifier: &str,
    export: &str,
) -> Option<Vec<NodeId>> {
    let ImportTarget::File(target_file) = ctx.graph.import_target(ctx.file, specifier)? else {
        return None;
    };
    ctx.graph
        .resolve_exported_callable_root(target_file, export)
}

pub(super) fn stable_imported_callable(
    ctx: &ResolveContext<'_>,
    specifier: &str,
    export: &str,
) -> bool {
    let Some(ImportTarget::File(target_file)) = ctx.graph.import_target(ctx.file, specifier) else {
        return false;
    };
    let Some((file, local)) = resolve_exported_value(ctx.graph, ctx.facts, target_file, export, 0)
    else {
        return false;
    };
    usable_ts(ctx.facts, &file).is_some_and(|ts| {
        // Anonymous default functions have an exported scope and no lexical binding.
        (local == "default" && ts.exported_functions.iter().any(|scope| scope == "default")
            || exact_local_callable(ts, &local, 0).is_some())
            && !is_reassigned_local(ts, &local, 0)
    })
}

pub(super) fn check_imported(
    ctx: &ResolveContext<'_>,
    display: &str,
    specifier: &str,
    export_path: &str,
    out: &mut ArgOutcome,
) -> ImportOutcome {
    let direct = if ctx.sinks.current.matches_target(specifier, export_path) {
        Some(false)
    } else {
        sink(ctx.effect, display)
    };
    if let Some(tx) = direct {
        out.merge_direct(display, tx);
    }
    let declared = direct.is_some()
        || ctx
            .sinks
            .known_imports
            .get(specifier)
            .is_some_and(|exports| exports.contains(export_path));
    let nodes = callable_import_nodes(ctx, specifier, export_path).unwrap_or_default();
    let outcome = if !nodes.is_empty() && stable_imported_callable(ctx, specifier, export_path) {
        ImportOutcome::Callable
    } else if declared || !nodes.is_empty() {
        ImportOutcome::Declared
    } else {
        ImportOutcome::Unresolved
    };
    for node in nodes {
        if ctx.sinks.current.contains_node(&node) {
            out.merge_direct(display, false);
        } else {
            out.push_node(ctx.excluded, node);
        }
    }
    outcome
}

pub(super) fn resolve_member(
    ctx: &ResolveContext<'_>,
    base: &ValueExpression,
    member: &str,
    out: &mut ArgOutcome,
) -> CallbackValue {
    let Some((name, scope, members)) = collect_member_chain(base, member) else {
        return CallbackValue::UNKNOWN;
    };
    if !matches!(scope, None | Some(0))
        || scope.is_some_and(|s| exact_local_callable(ctx.ts, name, s).is_some())
        || has_receiver_mutation(ctx.ts, name, scope)
    {
        return CallbackValue::UNKNOWN;
    }
    let Some(binding) = find_import_binding(ctx.ts, name) else {
        return CallbackValue::UNKNOWN;
    };
    let tail = members.join(".");
    let export_path = match binding.kind {
        ImportedBindingKind::Namespace => tail.clone(),
        ImportedBindingKind::Named => format!("{}.{tail}", binding.imported),
        ImportedBindingKind::Default => format!("default.{tail}"),
    };
    let display = format!("{name}.{tail}");
    let outcome = check_imported(ctx, &display, &binding.specifier, &export_path, out);
    let member = (ctx.depth < 4)
        .then(|| resolve_exported_object_member(ctx, binding, &members, out))
        .flatten();
    if matches!(outcome, ImportOutcome::Unresolved) && member.is_none() {
        out.unresolved = true;
    }
    if matches!(outcome, ImportOutcome::Callable) {
        CallbackValue::OBJECT
    } else {
        member.unwrap_or(CallbackValue::UNKNOWN)
    }
}

fn collect_member_chain<'a>(
    mut expr: &'a ValueExpression,
    tail: &'a str,
) -> Option<(&'a str, Option<usize>, Vec<&'a str>)> {
    let mut parts = vec![tail];
    while let ValueExpression::Member(base, member) = expr {
        parts.push(member.as_str());
        expr = base.as_ref();
    }
    let ValueExpression::Named { name, scope, .. } = expr else {
        return None;
    };
    parts.reverse();
    Some((name.as_str(), *scope, parts))
}
