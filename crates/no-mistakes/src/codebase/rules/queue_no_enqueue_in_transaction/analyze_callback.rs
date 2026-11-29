use super::analyze::{any_candidate_matches, exact_target, is_ambiguous, site_key, CallKey};
use super::builtins;
use super::callbacks::CallbackWalk;
use super::receivers::{classify_builtin_site, is_callback_param_handle, FileEnv};
use super::reexports::{self, ResolvedApi};
use crate::codebase::dependencies::extract::{CallableId, InvocationKind, ValueCall, ValueExpression};
use crate::codebase::dependencies::graph::{
    KnownCallTargetRef, ResolvedCallSite, ResolvedCallTarget,
};
use crate::fx::FxHashMap;

pub(super) fn drain_callbacks<'a>(
    env: &FileEnv<'a>,
    calls_by_key: &FxHashMap<CallKey<'a>, Vec<&'a ValueCall>>,
    sites_by_caller: &FxHashMap<CallableId, Vec<&'a ResolvedCallSite>>,
    walk: &mut CallbackWalk<'_>,
    cursors: &mut FxHashMap<(CallableId, CallableId, u32, &'a str), usize>,
) {
    while let Some((caller, tx_owner)) = walk.worklist.pop() {
        let Some(caller_sites) = sites_by_caller.get(&caller) else {
            continue;
        };
        for site in caller_sites {
            let key = site_key(site);
            let cursor = cursors.entry((tx_owner, caller, key.0, key.1)).or_insert(0);
            let call = calls_by_key.get(&key).and_then(|list| {
                list.iter()
                    .filter(|c| c.context == Some(caller))
                    .nth(*cursor)
                    .copied()
            });
            *cursor += 1;
            check_callback_site(env, site, call, tx_owner, walk);
        }
    }
}

pub(super) fn check_callback_site(
    env: &FileEnv<'_>,
    site: &ResolvedCallSite,
    call: Option<&ValueCall>,
    tx_owner: CallableId,
    walk: &mut CallbackWalk<'_>,
) {
    if site.invocation == InvocationKind::Construct {
        if let Some(call) = call.filter(|call| {
            env.builtin_construct_offsets.contains(&call.offset)
                && matches!(&call.callee, ValueExpression::Named { name, .. } if name == "Promise")
        }) {
            if let Some(ValueExpression::Callable(executor)) = call.arguments.first() {
                walk.promise_executors.insert((*executor, tx_owner));
            }
            walk.inspect_builtin(env, site, call, builtins::PROMISE_EXECUTOR, tx_owner);
        }
        return;
    }
    let ctx = env.ctx;
    if let Some(api) = exact_target(site) {
        if !call.is_some_and(|c| c.bound) {
            match reexports::follow_export(ctx, env.file, api.0, api.1, &|module, export| {
                ctx.targets.publishers.contains(&(module, export))
            }) {
                ResolvedApi::Target(..) if walk.site_is_deferred(env, site, tx_owner) => {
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
    } else if let ResolvedCallTarget::Global { name } = &site.target {
        if let (Some(builtin), Some(call)) = (builtins::global_target_callbacks(name), call) {
            walk.inspect_builtin(env, site, call, builtin, tx_owner);
        }
    } else if site.target == ResolvedCallTarget::Unknown
        && !is_callback_param_handle(call, tx_owner, &env.callback_params)
        && !is_promise_settler(env, site, call, tx_owner, walk)
    {
        if walk.defer_async && call.is_some_and(|call| {
            env.scoped_handle_calls.contains(&(call.offset, call.end))
        }) {
            return;
        }
        if let Some((call, builtin)) = call.and_then(|c| {
            classify_builtin_site(env, site, c, tx_owner, 0).map(|builtin| (c, builtin))
        }) {
            walk.inspect_builtin(env, site, call, builtin, tx_owner);
        } else {
            walk.report_unanalyzable(env, site,
                "unresolved call target inside transaction callback cannot be proved not to publish; use a statically resolvable call or move publishes after commit");
        }
    }
}

fn is_promise_settler(
    env: &FileEnv<'_>,
    site: &ResolvedCallSite,
    call: Option<&ValueCall>,
    tx_owner: CallableId,
    walk: &CallbackWalk<'_>,
) -> bool {
    let Some(owner) = site.caller_id else {
        return false;
    };
    walk.promise_executors.contains(&(owner, tx_owner))
        && matches!(call.map(|call| &call.callee),
            Some(ValueExpression::Named { name, scope: Some(scope), .. })
            if env.promise_settler_params.contains(&(owner, *scope, name.as_str())))
}

pub(super) fn any_global_callback(site: &ResolvedCallSite) -> bool {
    site.targets().any(|candidate| {
        matches!(
            candidate.target,
            KnownCallTargetRef::Global { name } if builtins::global_target_callbacks(name).is_some()
        )
    }) || site.alternatives.iter().any(any_global_callback)
}

#[cfg(test)]
#[path = "analyze_callback_tests.rs"]
mod tests;
