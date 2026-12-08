use super::super::config::{sink, Sinks};
use super::super::{CheckFactMap, DepGraph, NodeId};
use super::resolve_member::{has_receiver_mutation, resolve_exported_object_member};
use super::{exact_local_callable, is_reassigned_local, local_callable_node, ArgOutcome};
use crate::codebase::dependencies::extract::{
    ImportedBinding, ImportedBindingKind, InvocationKind, ValueExpression,
};
use crate::codebase::dependencies::graph::ImportTarget;
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::config::v2::schema::EffectKindConfig;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
pub(super) struct ResolveContext<'a> {
    pub graph: &'a DepGraph,
    pub facts: &'a CheckFactMap,
    pub ts: &'a TsFileFacts,
    pub file: &'a Path,
    pub sinks: &'a Sinks<'a>,
    pub effect: &'a EffectKindConfig,
    pub excluded: &'a [NodeId],
    pub mutated_exported_objects: &'a BTreeSet<(PathBuf, String)>,
    pub depth: u8,
}

pub(super) fn resolve_arg(ctx: &ResolveContext<'_>, arg: &ValueExpression, out: &mut ArgOutcome) {
    match arg {
        ValueExpression::Callable(cb_id) => {
            if let Some(node) = local_callable_node(ctx.ts, ctx.file, *cb_id) {
                out.push_node(ctx.excluded, node);
            }
        }
        ValueExpression::Named {
            name,
            scope,
            offset,
            ..
        } => {
            let mut matched = false;
            for cb_site in ctx.graph.call_sites_in_file(ctx.file) {
                if cb_site.offset == *offset
                    && cb_site.invocation == InvocationKind::Callback
                    && cb_site.source_callee == *name
                {
                    matched = true;
                    if let Some(tx) = ctx.sinks.match_site(cb_site) {
                        out.merge_direct(name, tx);
                    }
                    for node in cb_site.target_nodes() {
                        out.push_node(ctx.excluded, node.clone());
                    }
                }
            }
            if !matched {
                resolve_named(ctx, name, *scope, out);
            }
        }
        ValueExpression::Member(base, member) => {
            if let Some((name, scope, members)) = collect_member_chain(base.as_ref(), member) {
                resolve_member(ctx, name, scope, &members, out);
            }
        }
        ValueExpression::Default(inner, fallback) => {
            resolve_arg(ctx, inner, out);
            resolve_arg(ctx, fallback, out);
        }
        ValueExpression::Either(left, right) => {
            resolve_arg(ctx, left, out);
            resolve_arg(ctx, right, out);
        }
        _ => {}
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

fn resolve_named(ctx: &ResolveContext<'_>, name: &str, scope: Option<usize>, out: &mut ArgOutcome) {
    if let Some(s) = scope {
        if is_reassigned_local(ctx.ts, name, s) {
            return;
        }
        if let Some(cb_id) = exact_local_callable(ctx.ts, name, s) {
            if let Some(node) = local_callable_node(ctx.ts, ctx.file, cb_id) {
                out.push_node(ctx.excluded, node);
            }
            return;
        }
        if ctx.depth < 4 {
            if let Some(b) = ctx
                .ts
                .value_flow
                .bindings
                .iter()
                .find(|b| b.scope == s && b.name == name && b.immutable && b.invalidated_at.is_none())
            {
                let next_ctx = ResolveContext { depth: ctx.depth + 1, ..*ctx };
                resolve_arg(&next_ctx, &b.value, out);
                return;
            }
        }
    }
    if !matches!(scope, None | Some(0)) {
        return;
    }
    let Some(binding) = find_import_binding(ctx.ts, name) else {
        return;
    };
    let export_path = match binding.kind {
        ImportedBindingKind::Named => binding.imported.as_str(),
        ImportedBindingKind::Default => "default",
        ImportedBindingKind::Namespace => return,
    };
    check_imported(ctx, name, &binding.specifier, export_path, out);
}

fn resolve_member(
    ctx: &ResolveContext<'_>,
    name: &str,
    scope: Option<usize>,
    members: &[&str],
    out: &mut ArgOutcome,
) {
    if !matches!(scope, None | Some(0))
        || scope.is_some_and(|s| exact_local_callable(ctx.ts, name, s).is_some())
        || has_receiver_mutation(ctx.ts, name, scope)
    {
        return;
    }
    let Some(binding) = find_import_binding(ctx.ts, name) else {
        return;
    };
    let tail = members.join(".");
    let export_path = match binding.kind {
        ImportedBindingKind::Namespace => tail.clone(),
        ImportedBindingKind::Named => format!("{}.{tail}", binding.imported),
        ImportedBindingKind::Default => format!("default.{tail}"),
    };
    let display = format!("{name}.{tail}");
    check_imported(ctx, &display, &binding.specifier, &export_path, out);
    if ctx.depth < 4 {
        resolve_exported_object_member(ctx, binding, members, out);
    }
}

fn find_import_binding<'a>(ts: &'a TsFileFacts, name: &str) -> Option<&'a ImportedBinding> {
    ts.imported_bindings
        .iter()
        .find(|binding| !binding.is_type_only && binding.local == name)
}

fn check_imported(
    ctx: &ResolveContext<'_>,
    display: &str,
    specifier: &str,
    export_path: &str,
    out: &mut ArgOutcome,
) {
    if ctx.sinks.matches_target(specifier, export_path) {
        out.merge_direct(display, false);
    } else if let Some(tx) = sink(ctx.effect, display) {
        out.merge_direct(display, tx);
    }
    if let Some(ImportTarget::File(target_file)) = ctx.graph.import_target(ctx.file, specifier) {
        if let Some(nodes) = ctx
            .graph
            .resolve_exported_callable_root(target_file, export_path)
        {
            for node in nodes {
                if ctx.sinks.contains_node(&node) {
                    out.merge_direct(display, false);
                } else {
                    out.push_node(ctx.excluded, node);
                }
            }
        }
    }
}
