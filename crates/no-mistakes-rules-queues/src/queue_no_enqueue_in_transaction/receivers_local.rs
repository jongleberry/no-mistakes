use super::{
    classify_builtin_site, is_callback_param_handle, is_local_or_builtin_receiver, FileEnv,
};
use crate::call_graph::{CallSiteView, CallTargetKind};
use crate::queue_no_enqueue_in_transaction::analyze::exact_target;
use crate::queue_no_enqueue_in_transaction::builtins;
use crate::queue_no_enqueue_in_transaction::host::TransactionRuleHost;
use crate::queue_no_enqueue_in_transaction::reexports::{self, ResolvedApi};
use no_mistakes_ts_facts::extract::{CallableId, ImportedBinding, InvocationKind, ValueExpression};
use no_mistakes_ts_facts::fx::FxHashMap;

pub(super) fn is_clean_scoped_local<H: TransactionRuleHost>(
    env: &FileEnv<'_, H>,
    scope: usize,
    name: &str,
    method: &str,
    call_offset: u32,
    tx_owner: CallableId,
    depth: u8,
) -> bool {
    if env.publisher_typed_params.contains(&(scope, name))
        || (scope == 0 && env.imports.contains_key(name))
        || env.has_member_write(scope, name, method)
    {
        return false;
    }
    if env.params.contains(&(scope, name)) {
        return true;
    }
    if let Some(ctor) = env
        .file_facts
        .value_flow
        .builtin_const_bindings
        .get(&(scope, name.to_owned()))
    {
        return ctor.as_deref().is_none_or(builtins::is_builtin_constructor);
    }
    let Some(bound) = env.local_bindings.get(&(scope, name)) else {
        return false;
    };
    !matches!(bound, ValueExpression::Unknown)
        && is_local_or_builtin_receiver(
            env,
            bound,
            method,
            call_offset,
            tx_owner,
            depth.saturating_add(1),
        )
}

pub(super) fn is_opaque_handle_result<H: TransactionRuleHost>(
    env: &FileEnv<'_, H>,
    expr: &ValueExpression,
) -> bool {
    let expr = match expr {
        ValueExpression::Awaited(inner) => inner.as_ref(),
        other => other,
    };
    matches!(expr, ValueExpression::Call(start, end)
    if env.calls_by_span.get(&(*start, *end)).is_some_and(|call| {
        super::super::scoped_escapes::is_owned_handle_call(env, call, 0)
    }))
}

pub(super) fn inner_call_is_clean<H: TransactionRuleHost>(
    env: &FileEnv<'_, H>,
    start: u32,
    end: u32,
    tx_owner: CallableId,
    depth: u8,
) -> bool {
    env.calls_by_span
        .get(&(start, end))
        .copied()
        .is_some_and(|inner| {
            is_callback_param_handle(Some(inner), tx_owner, &env.callback_params)
                || super::super::scoped_escapes::is_owned_handle_call(env, inner, 0)
                || env
                    .sites_by_key
                    .get(&(inner.offset, inner.source_callee.as_str()))
                    .is_some_and(|sites| {
                        sites.iter().any(|site| {
                            site.invocation() == InvocationKind::Call
                                && match site.target_kind() {
                                    CallTargetKind::RepositoryFunction { .. }
                                    | CallTargetKind::Global { .. } => true,
                                    CallTargetKind::ModuleExport { .. } => exact_target(*site)
                                        .is_some_and(|api| {
                                            matches!(
                                                reexports::follow_export(
                                                    env.ctx,
                                                    env.file,
                                                    api.0,
                                                    api.1,
                                                    &|m, e| {
                                                        env.ctx.targets.publishers.contains(&(m, e))
                                                    },
                                                ),
                                                ResolvedApi::Other
                                            ) && !reexports::reaches_module(
                                                env.ctx,
                                                env.file,
                                                api.0,
                                                Some(api.1),
                                                &env.ctx.targets.publisher_modules,
                                            )
                                        }),
                                    CallTargetKind::Unknown => {
                                        classify_builtin_site(env, *site, inner, tx_owner, depth)
                                            .is_some()
                                    }
                                    CallTargetKind::Alternatives => false,
                                }
                        })
                    })
        })
}

pub(super) fn expr_is_import(
    mut expr: &ValueExpression,
    imports: &FxHashMap<&str, &ImportedBinding>,
) -> bool {
    while let ValueExpression::Member(inner, _) = expr {
        expr = inner.as_ref();
    }
    matches!(expr, ValueExpression::Named { name, scope: None | Some(0), .. } if imports.contains_key(name.as_str()))
}

// Shape proves the direct result only. A member or element can be a publisher.
pub(super) fn direct_array_result<H: TransactionRuleHost>(
    env: &FileEnv<'_, H>,
    receiver: &ValueExpression,
) -> bool {
    if env.array_returns.is_empty() {
        return false;
    }
    let mut receiver = receiver;
    for _ in 0..4 {
        let ValueExpression::Named {
            name,
            scope: Some(scope),
            ..
        } = receiver
        else {
            break;
        };
        let key = (*scope, name.as_str());
        let Some(bound) = env.local_bindings.get(&key) else {
            return false;
        };
        if !env.single_uses.contains(&key) || env.invalidated_locals.contains(&key) {
            return false;
        }
        receiver = bound;
    }
    let ValueExpression::Call(start, end) = receiver else {
        return false;
    };
    let Some(call) = env.calls_by_span.get(&(*start, *end)) else {
        return false;
    };
    let key = (call.offset, call.source_callee.as_str());
    env.sites_by_key.get(&key).is_some_and(|sites| {
        sites.iter().any(|site| {
            site.invocation() == InvocationKind::Call
                && matches!(site.target_kind(), CallTargetKind::Alternatives)
                && !site.has_unknown_target()
                && site.targets().len() > 0
                && site.targets().all(|candidate| {
                    candidate.symbol_node.is_some_and(|node| {
                        node.file == env.file
                            && node
                                .callable_id
                                .is_some_and(|id| env.array_returns.contains(&id))
                    })
                })
        })
    })
}
