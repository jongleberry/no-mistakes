use super::super::config::{sink, Sinks};
use super::super::{DepGraph, NodeId};
use crate::codebase::dependencies::extract::{
    CallableId, ImportedBindingKind, InvocationKind, ValueExpression,
};
use crate::codebase::dependencies::graph::ImportTarget;
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::config::v2::schema::EffectKindConfig;
use std::path::Path;

pub(super) struct ResolveContext<'a> {
    pub graph: &'a DepGraph,
    pub ts: &'a TsFileFacts,
    pub file: &'a Path,
    pub sinks: &'a Sinks<'a>,
    pub effect: &'a EffectKindConfig,
    pub excluded: &'a [NodeId],
}

#[derive(Default)]
pub(super) struct ArgOutcome {
    pub arg_nodes: Vec<NodeId>,
    pub direct_sink: Option<(String, bool)>,
}

impl ArgOutcome {
    fn push_node(&mut self, excluded: &[NodeId], node: NodeId) {
        if excluded.binary_search(&node).is_err() {
            self.arg_nodes.push(node);
        }
    }

    fn merge_direct(&mut self, name: &str, transaction: bool) {
        match &self.direct_sink {
            Some((_, existing_tx)) if !*existing_tx => {}
            _ => self.direct_sink = Some((name.to_string(), transaction)),
        }
    }
}

pub(super) fn resolve_arg(ctx: &ResolveContext<'_>, arg: &ValueExpression, out: &mut ArgOutcome) {
    match arg {
        ValueExpression::Callable(cb_id) => {
            if let Some(node) = local_callable_node(ctx.ts, ctx.file, *cb_id) {
                out.push_node(ctx.excluded, node);
            }
        }
        ValueExpression::Named { name, scope, offset, .. } => {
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
            if let ValueExpression::Named { name, scope, .. } = base.as_ref() {
                resolve_member(ctx, name, *scope, member, out);
            }
        }
        ValueExpression::Default(inner, _) => resolve_arg(ctx, inner, out),
        ValueExpression::Either(left, right) => {
            resolve_arg(ctx, left, out);
            resolve_arg(ctx, right, out);
        }
        _ => {}
    }
}

fn resolve_named(ctx: &ResolveContext<'_>, name: &str, scope: Option<usize>, out: &mut ArgOutcome) {
    if let Some(cb_id) = find_local_callable(ctx.ts, name, scope) {
        if let Some(node) = local_callable_node(ctx.ts, ctx.file, cb_id) {
            out.push_node(ctx.excluded, node);
        }
        return;
    }
    if !matches!(scope, None | Some(0)) {
        return;
    }
    let Some(binding) = ctx
        .ts
        .imported_bindings
        .iter()
        .find(|binding| !binding.is_type_only && binding.local == name)
    else {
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
    member: &str,
    out: &mut ArgOutcome,
) {
    if !matches!(scope, None | Some(0)) || find_local_callable(ctx.ts, name, scope).is_some() {
        return;
    }
    let Some(binding) = ctx
        .ts
        .imported_bindings
        .iter()
        .find(|binding| !binding.is_type_only && binding.local == name)
    else {
        return;
    };
    let export_path = match binding.kind {
        ImportedBindingKind::Namespace => member.to_string(),
        ImportedBindingKind::Named => format!("{}.{member}", binding.imported),
        ImportedBindingKind::Default => format!("default.{member}"),
    };
    let display = format!("{name}.{member}");
    check_imported(ctx, &display, &binding.specifier, &export_path, out);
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
        if let Some(nodes) = ctx.graph.resolve_exported_callable_root(target_file, export_path) {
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

fn find_local_callable(ts: &TsFileFacts, name: &str, scope: Option<usize>) -> Option<CallableId> {
    let mut current = scope;
    while let Some(id) = current {
        if let Some((_, _, cb_id)) = ts
            .callable_bindings
            .iter()
            .find(|(binding_scope, binding_name, _)| *binding_scope == id && binding_name == name)
        {
            return Some(*cb_id);
        }
        current = ts
            .lexical_scope_parents
            .iter()
            .find(|(child, _)| *child == id)
            .and_then(|(_, parent)| *parent);
    }
    None
}

fn local_callable_node(ts: &TsFileFacts, file: &Path, cb_id: CallableId) -> Option<NodeId> {
    let scope = ts
        .callable_scope_ids
        .iter()
        .find(|(id, _)| *id == cb_id)
        .map(|(_, scope)| scope.as_str())?;
    Some(NodeId::callable(file, scope, cb_id))
}
