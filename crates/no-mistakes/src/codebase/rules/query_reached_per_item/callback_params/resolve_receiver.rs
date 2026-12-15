use super::export_lookup::{lookup_exported_binding, ExportLookup};
use super::resolve::{resolve_arg, ResolveContext};
use super::resolve_import::{find_import_binding, named_import};
use super::resolve_member::has_receiver_mutation;
use super::resolve_member_import::resolve_imported_member;
use super::value_proof::{has_callable_mutation, object_is_thenable, CallbackValue};
use super::{exact_local_callable, is_reassigned_local, usable_ts, ArgOutcome};
use crate::codebase::dependencies::extract::{
    ImportedBindingKind, ShortCircuitOperator, ValueExpression,
};
use crate::codebase::ts_source::facts::TsFileFacts;

fn local_binding_expr<'a>(
    ts: &'a TsFileFacts,
    name: &str,
    scope: usize,
) -> Option<&'a ValueExpression> {
    let binding = ts
        .value_flow
        .bindings
        .iter()
        .find(|b| b.scope == scope && b.name == name && b.immutable && b.invalidated_at.is_none())?;
    if matches!(
        binding.value,
        ValueExpression::Derived(_) | ValueExpression::Unknown
    ) {
        return ts
            .value_flow
            .callbacks
            .invocation_bindings
            .get(&scope)
            .and_then(|map| map.get(name))
            .or_else(|| {
                ts.value_flow
                    .callbacks
                    .bindings
                    .get(&scope)
                    .and_then(|map| map.get(name))
            })
            .or(Some(&binding.value));
    }
    Some(&binding.value)
}

pub(super) fn resolve_member_on_expr(
    ctx: &ResolveContext<'_>,
    receiver: &ValueExpression,
    members: &[&str],
    out: &mut ArgOutcome,
) -> CallbackValue {
    let Some((&first, rest)) = members.split_first() else {
        return resolve_arg(ctx, receiver, out);
    };
    match receiver {
        ValueExpression::Named { name, scope, .. } => resolve_member_named(ctx, name, *scope, members, out),
        ValueExpression::Member(inner_base, inner_prop) => {
            let mut combined = Vec::with_capacity(members.len() + 1);
            combined.push(inner_prop.as_str());
            combined.extend_from_slice(members);
            resolve_member_on_expr(ctx, inner_base, &combined, out)
        }
        ValueExpression::Object(props, _) | ValueExpression::OpenObject(props, _, _) => {
            let Some(prop_val) = props.get(first) else {
                out.unresolved |= ctx.await_result;
                return CallbackValue::UNKNOWN;
            };
            if rest.is_empty() {
                resolve_arg(ctx, prop_val, out)
            } else {
                resolve_member_on_expr(ctx, prop_val, rest, out)
            }
        }
        ValueExpression::Call(..) => {
            out.unresolved = true;
            CallbackValue::UNKNOWN
        }
        ValueExpression::Awaited(inner) => {
            if !object_is_thenable(inner) && matches!(inner.as_ref(), ValueExpression::Object(..)) {
                resolve_member_on_expr(ctx, inner, members, out)
            } else {
                out.unresolved = true;
                CallbackValue::UNKNOWN
            }
        }
        ValueExpression::Nullish(..)
        | ValueExpression::Either(..)
        | ValueExpression::Default(..)
        | ValueExpression::ShortCircuit(..) => resolve_member_conditional(ctx, receiver, members, out),
        _ => {
            out.unresolved |= ctx.await_result;
            CallbackValue::UNKNOWN
        }
    }
}

fn resolve_member_named(
    ctx: &ResolveContext<'_>,
    name: &str,
    scope: Option<usize>,
    members: &[&str],
    out: &mut ArgOutcome,
) -> CallbackValue {
    if let Some(s) = scope {
        let imported_shadow_free = s != 0 || find_import_binding(ctx.ts, name).is_none();
        if imported_shadow_free
            && ctx.depth < 4
            && exact_local_callable(ctx.ts, name, s).is_none()
            && !is_reassigned_local(ctx.ts, name, s)
            && !has_receiver_mutation(ctx.ts, name, Some(s))
        {
            if let Some(expr) = local_binding_expr(ctx.ts, name, s) {
                let next_ctx = ResolveContext { depth: ctx.depth + 1, ..*ctx };
                return resolve_member_on_expr(&next_ctx, expr, members, out);
            }
        }
    }
    if matches!(scope, None | Some(0))
        && !scope.is_some_and(|s| exact_local_callable(ctx.ts, name, s).is_some())
        && !has_receiver_mutation(ctx.ts, name, scope)
    {
        if let Some(binding) = find_import_binding(ctx.ts, name) {
            return resolve_imported_member(ctx, binding, name, members, out);
        }
    }
    out.unresolved |= ctx.await_result;
    CallbackValue::UNKNOWN
}

fn resolve_member_conditional(
    ctx: &ResolveContext<'_>,
    receiver: &ValueExpression,
    members: &[&str],
    out: &mut ArgOutcome,
) -> CallbackValue {
    match receiver {
        ValueExpression::Nullish(left, right) => {
            let lv = eval_receiver_value(ctx, left);
            let left_val = resolve_member_filtered(
                ctx,
                left,
                members,
                ReceiverFilter::NonNullish,
                out,
            );
            let combined = if lv.nullish {
                union_opt(
                    left_val,
                    Some(resolve_member_on_expr(ctx, right, members, out)),
                )
            } else {
                left_val
            };
            combined.unwrap_or(CallbackValue::UNKNOWN)
        }
        ValueExpression::Either(left, right) | ValueExpression::Default(left, right) => {
            resolve_member_on_expr(ctx, left, members, out)
                .union(resolve_member_on_expr(ctx, right, members, out))
        }
        ValueExpression::ShortCircuit(ShortCircuitOperator::Or, left, right) => {
            let lv = eval_receiver_value(ctx, left);
            let left_val = resolve_member_filtered(
                ctx,
                left,
                members,
                ReceiverFilter::Truthy,
                out,
            );
            let combined = if lv.nullish || lv.falsy_non_nullish {
                union_opt(
                    left_val,
                    Some(resolve_member_on_expr(ctx, right, members, out)),
                )
            } else {
                left_val
            };
            combined.unwrap_or(CallbackValue::UNKNOWN)
        }
        ValueExpression::ShortCircuit(ShortCircuitOperator::And, left, right) => {
            let lv = eval_receiver_value(ctx, left);
            if lv.truthy {
                lv.only_falsy().union(resolve_member_on_expr(ctx, right, members, out))
            } else {
                lv
            }
        }
        _ => CallbackValue::UNKNOWN,
    }
}

include!("resolve_receiver_value.rs");

#[cfg(test)]
#[path = "resolve_receiver_tests.rs"]
mod tests;
