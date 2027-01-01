use super::super::{CheckFactMap, DepGraph, NodeId};
use super::resolve_awaited::resolve_awaited_reference;
use super::resolve_member_import::resolve_member;
use super::value_proof::{
    has_callable_mutation, is_native_promise_resolve, object_is_thenable, CallbackValue,
};
use super::{
    exact_local_callable, is_reassigned_local, local_callable_node, ArgOutcome, CallbackSinks,
    PerItemParamIndex,
};
use no_mistakes_core::codebase::dependencies::extract::{
    InvocationKind, ShortCircuitOperator, ValueExpression,
};
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_core::config::v2::schema::EffectKindConfig;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[path = "resolve_conditional.rs"]
mod conditional;
#[path = "resolve_named.rs"]
mod named;
use named::resolve_named;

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
            let awaited = ResolveContext {
                await_result: true,
                ..*ctx
            };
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
            if arithmetic_factory(ctx, *start, *end) {
                return CallbackValue::FRESH_FUNCTION;
            }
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

fn resolve_named_sites(
    ctx: &ResolveContext<'_>,
    name: &str,
    offset: u32,
    out: &mut ArgOutcome,
) -> bool {
    let mut matched = false;
    for cb_site in ctx.graph.call_sites_in_file(ctx.file) {
        if cb_site.offset == offset
            && cb_site.invocation == InvocationKind::Callback
            && cb_site.source_callee.as_ref() == name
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

fn arithmetic_factory(ctx: &ResolveContext<'_>, start: u32, end: u32) -> bool {
    let flow = &ctx.ts.value_flow;
    if flow.callbacks.arithmetic_factories.is_empty() {
        return false;
    }
    let Some(call) = flow
        .calls
        .iter()
        .find(|call| call.offset == start && call.end == end)
    else {
        return false;
    };
    let ValueExpression::Named {
        name,
        scope: Some(scope),
        ..
    } = &call.callee
    else {
        return false;
    };
    !call.bound
        && call.arguments.is_empty()
        && !is_reassigned_local(ctx.ts, name, *scope)
        && exact_local_callable(ctx.ts, name, *scope)
            .is_some_and(|id| flow.callbacks.arithmetic_factories.contains(&id))
}
