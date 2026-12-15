use super::super::{CheckFactMap, DepGraph, NodeId};
use super::resolve_awaited::resolve_awaited_reference;
use super::resolve_import::{check_imported, named_import, stable_named, ImportOutcome};
use super::resolve_member_import::resolve_member;
use super::value_proof::{
    has_callable_mutation, is_native_promise_resolve, object_is_thenable, CallbackValue,
};
use super::{
    exact_local_callable, is_reassigned_local, local_callable_node, ArgOutcome, CallbackSinks, PerItemParamIndex,
};
use crate::codebase::dependencies::extract::{
    InvocationKind, ShortCircuitOperator, ValueExpression,
};
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::config::v2::schema::EffectKindConfig;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[path = "resolve_conditional.rs"]
mod conditional;

#[derive(Clone, Copy)]
pub(super) struct ResolveContext<'a> {
    pub graph: &'a DepGraph,
    pub facts: &'a CheckFactMap,
    pub(super) calls: &'a PerItemParamIndex,
    pub(super) entry: &'a Path,
    pub ts: &'a TsFileFacts,
    pub file: &'a Path,
    pub sinks: CallbackSinks<'a>,
    pub effect: &'a EffectKindConfig,
    pub excluded: &'a [NodeId],
    pub mutated_exported_objects: &'a BTreeSet<(PathBuf, String)>,
    pub depth: u8,
    pub await_result: bool,
}

// Runtime value possibilities are tracked independently of effect matches.
pub(super) fn resolve_arg(
    ctx: &ResolveContext<'_>,
    arg: &ValueExpression,
    out: &mut ArgOutcome,
) -> CallbackValue {
    if ctx.await_result && matches!(arg, ValueExpression::Named { .. }) {
        return resolve_awaited_reference(ctx, arg, out);
    }
    match arg {
        ValueExpression::Callable(cb_id) => {
            if let Some(node) = local_callable_node(ctx.ts, ctx.file, *cb_id) {
                out.push_node(ctx.excluded, node);
            }
            CallbackValue::FRESH_FUNCTION
        }
        ValueExpression::Named {
            name,
            scope,
            offset,
            ..
        } => {
            let matched = resolve_named_sites(ctx, name, *offset, out);
            resolve_named(ctx, name, *scope, matched, out)
        }
        ValueExpression::Member(base, member) => resolve_member(ctx, base, member, out),
        ValueExpression::OpaqueMember(receiver) => {
            let mut provenance = ArgOutcome::default();
            resolve_arg(ctx, receiver, &mut provenance);
            out.unresolved |= provenance.unresolved;
            CallbackValue::UNKNOWN
        }
        ValueExpression::Default(left, right) | ValueExpression::Either(left, right) => {
            let left = resolve_arg(ctx, left, out);
            left.union(resolve_arg(ctx, right, out))
        }
        ValueExpression::Nullish(left, right) => {
            let left = resolve_arg(ctx, left, out);
            if left.nullish {
                left.non_nullish().union(resolve_arg(ctx, right, out))
            } else {
                left
            }
        }
        ValueExpression::ShortCircuit(ShortCircuitOperator::Or, left, right) => {
            let left = resolve_arg(ctx, left, out);
            if left.nullish || left.falsy_non_nullish {
                left.only_truthy().union(resolve_arg(ctx, right, out))
            } else {
                left
            }
        }
        ValueExpression::ShortCircuit(ShortCircuitOperator::And, left, right) => {
            // A falsy left operand cannot be the callback. A truthy left
            // operand selects the right value, even if the left is callable.
            let left = resolve_arg(ctx, left, &mut ArgOutcome::default());
            if left.truthy {
                left.only_falsy().union(resolve_arg(ctx, right, out))
            } else {
                left
            }
        }
        ValueExpression::Awaited(inner) => {
            let awaited = ResolveContext { await_result: true, ..*ctx };
            resolve_arg(&awaited, inner, out).awaited()
        }
        ValueExpression::Null | ValueExpression::Undefined => CallbackValue::NULLISH,
        ValueExpression::Scalar(truthy) => CallbackValue::scalar(*truthy),
        ValueExpression::Object(..)
        | ValueExpression::OpenObject(..)
        | ValueExpression::Array(..) => {
            if object_is_thenable(arg) {
                out.unresolved |= ctx.await_result;
                CallbackValue::OBJECT
            } else {
                CallbackValue::NON_THENABLE_OBJECT
            }
        }
        ValueExpression::Call(start, end) => {
            out.unresolved = true;
            if ctx.await_result && is_native_promise_resolve(ctx, *start, *end) {
                CallbackValue::OBJECT
            } else {
                CallbackValue::UNKNOWN
            }
        }
        _ => CallbackValue::UNKNOWN,
    }
}

fn resolve_named_sites(ctx: &ResolveContext<'_>, name: &str, offset: u32, out: &mut ArgOutcome) -> bool {
    let mut matched = false;
    for cb_site in ctx.graph.call_sites_in_file(ctx.file) {
        if cb_site.offset == offset
            && cb_site.invocation == InvocationKind::Callback
            && cb_site.source_callee == name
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
    matched
}

fn resolve_named(
    ctx: &ResolveContext<'_>,
    name: &str,
    scope: Option<usize>,
    matched: bool,
    out: &mut ArgOutcome,
) -> CallbackValue {
    if let Some(value) = conditional::resolve_binding(ctx, name, scope, out) {
        return value;
    }
    if matched {
        return CallbackValue::from_known_callable(stable_named(ctx, name, scope));
    }
    if let Some(s) = scope {
        if is_reassigned_local(ctx.ts, name, s) {
            return CallbackValue::UNKNOWN;
        }
        if let Some(cb_id) = exact_local_callable(ctx.ts, name, s) {
            if let Some(node) = local_callable_node(ctx.ts, ctx.file, cb_id) {
                out.push_node(ctx.excluded, node);
            }
            return CallbackValue::OBJECT;
        }
        if ctx.depth < 4 {
            if let Some(b) = ctx.ts.value_flow.bindings.iter().find(|b| {
                b.scope == s && b.name == name && b.immutable && b.invalidated_at.is_none()
            }) {
                let next_ctx = ResolveContext {
                    depth: ctx.depth + 1,
                    ..*ctx
                };
                let mut value = resolve_arg(&next_ctx, &b.value, out);
                if has_callable_mutation(ctx.ts, name, s) {
                    value.thenable = true;
                    value.preserved_callable = false;
                    out.unresolved |= ctx.await_result;
                }
                return value;
            }
        }
    }
    let Some((specifier, export)) = named_import(ctx.ts, name, scope) else {
        return CallbackValue::UNKNOWN;
    };
    match check_imported(ctx, name, specifier, export, out) {
        ImportOutcome::Callable => CallbackValue::OBJECT,
        ImportOutcome::Declared => CallbackValue::UNKNOWN,
        ImportOutcome::Unresolved => {
            out.unresolved = true;
            CallbackValue::UNKNOWN
        }
    }
}
