use super::analyze::{any_candidate_matches, exact_target, is_ambiguous, site_key, CallKey};
use super::builtins;
use super::builtins_env;
use super::callbacks::CallbackWalk;
use super::callbacks_deferred::CallbackContext;
use super::host::TransactionRuleHost;
use super::receivers::{classify_builtin_site, is_callback_param_handle, FileEnv};
use super::reexports::{self, ResolvedApi};
use super::scoped_escapes::{self, EscapeChecks, HelperMemo, WriteCutoff};
use crate::call_graph::{CallSiteView, CallTargetKind, KnownTargetRef};
use no_mistakes_ts_facts::extract::{CallableId, InvocationKind, ValueCall};
use no_mistakes_ts_facts::fx::FxHashMap;

pub(super) fn drain_callbacks<'a, H: TransactionRuleHost>(
    env: &FileEnv<'a, H>,
    calls_by_key: &FxHashMap<CallKey<'a>, Vec<&'a ValueCall>>,
    sites_by_caller: &FxHashMap<CallableId, Vec<&'a H::Site>>,
    cutoff: WriteCutoff,
    walk: &mut CallbackWalk<'_>,
    helper_publishes: &mut HelperMemo,
) {
    let mut cursors = FxHashMap::default();
    let escapes = EscapeChecks {
        env,
        sites_by_caller,
        calls_by_key,
    };
    while let Some((caller, context)) = walk.worklist.pop() {
        if walk.defer_async {
            escapes.storage(
                Some(caller),
                0..u32::MAX,
                cutoff,
                walk,
                helper_publishes,
                |_| {},
            );
        }
        cursors.clear();
        let Some(caller_sites) = sites_by_caller.get(&caller) else {
            continue;
        };
        for site in caller_sites {
            let key = site_key(*site);
            let cursor = cursors.entry(key).or_insert(0);
            let call = calls_by_key.get(&key).and_then(|list| {
                list.iter()
                    .filter(|c| c.context == Some(caller))
                    .nth(*cursor)
                    .copied()
            });
            *cursor += 1;
            if let Some(call) = call.filter(|_| walk.defer_async) {
                let builtin = scoped_escapes::followed_builtin(env, *site, call, context, false);
                if escapes.arguments(call, builtin, cutoff, helper_publishes) {
                    walk.report_unanalyzable(env, *site, scoped_escapes::ARGUMENT);
                    if builtin.is_none() && exact_target(*site).is_none() {
                        continue;
                    }
                }
            }
            check_callback_site(env, *site, call, context, walk, || {
                super::scoped::helpers::may_call_publisher(
                    env,
                    *site,
                    call,
                    cutoff,
                    sites_by_caller,
                    calls_by_key,
                    helper_publishes,
                )
            });
        }
    }
}

fn check_callback_site<H: TransactionRuleHost>(
    env: &FileEnv<'_, H>,
    site: &H::Site,
    call: Option<&ValueCall>,
    context: CallbackContext,
    walk: &mut CallbackWalk<'_>,
    publishes_through_local_helper: impl FnOnce() -> bool,
) {
    if site.invocation() == InvocationKind::Construct {
        if let Some(call) = call.filter(|call| builtins_env::is_promise_constructor(env, call)) {
            walk.inspect_builtin(env, site, call, builtins::PROMISE_EXECUTOR, context);
        }
        return;
    }
    let ctx = env.ctx;
    if let Some(api) = exact_target(site) {
        if !call.is_some_and(|c| c.bound) {
            match reexports::follow_export(ctx, env.file, api.0, api.1, &|module, export| {
                ctx.targets.publishers.contains(&(module, export))
            }) {
                ResolvedApi::Target(..) if walk.site_is_deferred(env, site, context) => {
                    walk.report_deferred(env, site);
                }
                ResolvedApi::Target(spec, export) => {
                    walk.report_publish(env, site, (spec.as_str(), export.as_str()));
                }
                ResolvedApi::Unanalyzable => {
                    walk.report_unanalyzable(env, site,
                        "unresolved call target inside transaction callback cannot be proved not to publish; use a statically resolvable call or move publishes after commit");
                }
                ResolvedApi::Other => {}
            }
        }
    } else if is_ambiguous(site)
        && (any_candidate_matches(site, |api| {
            matches!(
                reexports::follow_export(ctx, env.file, api.0, api.1, &|module, export| {
                    ctx.targets.publishers.contains(&(module, export))
                }),
                ResolvedApi::Target(..) | ResolvedApi::Unanalyzable
            )
        }) || site.has_unknown_target()
            || any_global_callback(site))
    {
        walk.report_unanalyzable(env, site,
            "ambiguous call target inside transaction callback may invoke a configured publisher; call a single known target or move publishes after commit");
    } else if let CallTargetKind::Global { name } = site.target_kind() {
        if let (Some(builtin), Some(call)) = (builtins::global_target_callbacks(name), call) {
            walk.inspect_builtin(env, site, call, builtin, context);
        }
    } else if site.target_kind() == CallTargetKind::Unknown
        && !is_callback_param_handle(call, context.tx_owner, &env.callback_params)
        && !is_promise_settler(env, site, call, context)
    {
        if walk.defer_async
            && call.is_some_and(|call| env.scoped_handle_calls.contains(&(call.offset, call.end)))
        {
            return;
        }
        if let Some((call, builtin)) = call.and_then(|c| {
            classify_builtin_site(env, site, c, context.tx_owner, 0).map(|builtin| (c, builtin))
        }) {
            walk.inspect_builtin(env, site, call, builtin, context);
        } else {
            walk.report_unanalyzable(env, site,
                "unresolved call target inside transaction callback cannot be proved not to publish; use a statically resolvable call or move publishes after commit");
        }
    } else if walk.defer_async
        && !call.is_some_and(|call| call.bound)
        && publishes_through_local_helper()
    {
        if walk.site_is_deferred(env, site, context) {
            walk.report_deferred(env, site);
        } else {
            walk.report_unanalyzable(env, site, super::scoped_candidates::UNRESOLVED);
        }
    }
}

fn is_promise_settler<H: TransactionRuleHost>(
    env: &FileEnv<'_, H>,
    site: &H::Site,
    call: Option<&ValueCall>,
    context: CallbackContext,
) -> bool {
    context.promise_executor
        && call.is_some_and(|call| env.is_promise_settler_param(site.caller_id(), &call.callee))
}

pub(super) fn any_global_callback<S: CallSiteView>(site: &S) -> bool {
    site.targets().any(|candidate| {
        matches!(
            candidate.target,
            KnownTargetRef::Global { name } if builtins::global_target_callbacks(name).is_some()
        )
    }) || site.alternatives().iter().any(any_global_callback)
}

#[cfg(test)]
#[path = "analyze_callback_tests.rs"]
mod tests;
