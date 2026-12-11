use super::super::{CheckFactMap, DepGraph, NodeId};
use super::resolve_import::{
    check_imported, named_import, resolve_member, stable_imported_callable, ImportOutcome,
};
use super::{
    exact_local_callable, is_reassigned_local, local_callable_node, ArgOutcome, CallbackSinks,
};
use crate::codebase::dependencies::extract::{InvocationKind, ShortCircuitOperator, ValueExpression};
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
    pub sinks: CallbackSinks<'a>,
    pub effect: &'a EffectKindConfig,
    pub excluded: &'a [NodeId],
    pub mutated_exported_objects: &'a BTreeSet<(PathBuf, String)>,
    pub depth: u8,
}

// The result proves truthiness independently of any effect match.
pub(super) fn resolve_arg(
    ctx: &ResolveContext<'_>,
    arg: &ValueExpression,
    out: &mut ArgOutcome,
) -> bool {
    match arg {
        ValueExpression::Callable(cb_id) => {
            if let Some(node) = local_callable_node(ctx.ts, ctx.file, *cb_id) {
                out.push_node(ctx.excluded, node);
            }
            true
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
                    if let Some(tx) = ctx.sinks.current.match_site(cb_site) {
                        matched = true;
                        out.merge_direct(name, tx);
                    }
                    for node in cb_site.target_nodes() {
                        matched = true;
                        out.push_node(ctx.excluded, node.clone());
                    }
                }
            }
            if matched {
                stable_named(ctx, name, *scope)
            } else {
                resolve_named(ctx, name, *scope, out)
            }
        }
        ValueExpression::Member(base, member) => resolve_member(ctx, base, member, out),
        ValueExpression::Default(left, right) | ValueExpression::Either(left, right) => {
            let left_non_nullish = resolve_arg(ctx, left, out);
            let right_non_nullish = resolve_arg(ctx, right, out);
            left_non_nullish && right_non_nullish
        }
        ValueExpression::Nullish(left, right) => {
            if resolve_arg(ctx, left, out) {
                return true;
            }
            let right_truthy = resolve_arg(ctx, right, out);
            matches!(left.as_ref(), ValueExpression::Null | ValueExpression::Undefined) && right_truthy
        }
        ValueExpression::ShortCircuit(ShortCircuitOperator::Or, left, right) => {
            resolve_arg(ctx, left, out) || resolve_arg(ctx, right, out)
        }
        ValueExpression::ShortCircuit(ShortCircuitOperator::And, left, right) => {
            if matches!(left.as_ref(), ValueExpression::Null | ValueExpression::Undefined) {
                return false;
            }
            // A falsy left operand cannot be the callback. A truthy left
            // operand selects the right value, even if the left is callable.
            let left_truthy = resolve_arg(ctx, left, &mut ArgOutcome::default());
            let right_truthy = resolve_arg(ctx, right, out);
            left_truthy && right_truthy
        }
        ValueExpression::Awaited(inner) => {
            resolve_arg(ctx, inner, out);
            false
        }
        ValueExpression::Object(..)
        | ValueExpression::OpenObject(..)
        | ValueExpression::Array(..) => true,
        ValueExpression::Call(..) => {
            out.unresolved = true;
            false
        }
        _ => false,
    }
}

fn stable_named(ctx: &ResolveContext<'_>, name: &str, scope: Option<usize>) -> bool {
    if let Some(scope) = scope {
        if is_reassigned_local(ctx.ts, name, scope) {
            return false;
        }
        if exact_local_callable(ctx.ts, name, scope).is_some() {
            return true;
        }
    }
    named_import(ctx.ts, name, scope)
        .is_some_and(|(specifier, export)| stable_imported_callable(ctx, specifier, export))
}

fn resolve_named(
    ctx: &ResolveContext<'_>,
    name: &str,
    scope: Option<usize>,
    out: &mut ArgOutcome,
) -> bool {
    if let Some(s) = scope {
        if is_reassigned_local(ctx.ts, name, s) {
            return false;
        }
        if let Some(cb_id) = exact_local_callable(ctx.ts, name, s) {
            if let Some(node) = local_callable_node(ctx.ts, ctx.file, cb_id) {
                out.push_node(ctx.excluded, node);
            }
            return true;
        }
        if ctx.depth < 4 {
            if let Some(b) = ctx.ts.value_flow.bindings.iter().find(|b| {
                b.scope == s && b.name == name && b.immutable && b.invalidated_at.is_none()
            }) {
                let next_ctx = ResolveContext {
                    depth: ctx.depth + 1,
                    ..*ctx
                };
                return resolve_arg(&next_ctx, &b.value, out);
            }
        }
    }
    let Some((specifier, export)) = named_import(ctx.ts, name, scope) else {
        return false;
    };
    match check_imported(ctx, name, specifier, export, out) {
        ImportOutcome::Callable => true,
        ImportOutcome::Declared => false,
        ImportOutcome::Unresolved => {
            out.unresolved = true;
            false
        }
    }
}
