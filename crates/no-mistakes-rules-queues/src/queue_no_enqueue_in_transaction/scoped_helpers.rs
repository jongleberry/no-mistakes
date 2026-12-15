#[path = "scoped_helper_values.rs"]
mod scoped_helper_values;
use super::super::{
    builtins, builtins_env,
    host::TransactionRuleHost,
    receivers::classify_builtin_site,
    scoped_escapes::{HelperMemo, WriteCutoff},
};
use super::{reexports, site_key, FileEnv, ResolvedApi};
use crate::call_graph::{CallSiteView, CallTargetKind, KnownTargetRef, SymbolNodeRef};
use no_mistakes_ts_facts::extract::{CallableId, InvocationKind, ValueCall, ValueExpression};
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
pub(in super::super) use scoped_helper_values::{
    argument_escapes, callback_binding, callback_publishes,
};
use scoped_helper_values::{
    collect_promise_executors, discarded_generator, unproven_member_callback,
    unresolved_import_reaches_publisher,
};
use std::path::Path;

pub(super) fn local_targets<'a, S: CallSiteView>(file: &'a Path, site: &'a S) -> Vec<CallableId> {
    let mut ids = Vec::new();
    collect_local_targets(file, site, &mut ids);
    ids
}

fn collect_local_targets<S: CallSiteView>(file: &Path, site: &S, out: &mut Vec<CallableId>) {
    for candidate in site.targets() {
        if let Some(id) = candidate.symbol_node.and_then(|n| local_node(file, n)) {
            out.push(id);
        }
    }
    for alt in site.alternatives() {
        collect_local_targets(file, alt, out);
    }
}

fn local_node(file: &Path, node: SymbolNodeRef<'_>) -> Option<CallableId> {
    (node.file == file).then_some(node.callable_id).flatten()
}

pub(in super::super) fn may_call_publisher<H: TransactionRuleHost>(
    env: &FileEnv<'_, H>,
    site: &H::Site,
    call: Option<&ValueCall>,
    cutoff: WriteCutoff,
    sites_by_caller: &FxHashMap<CallableId, Vec<&H::Site>>,
    calls_by_key: &FxHashMap<super::CallKey<'_>, Vec<&ValueCall>>,
    memo: &mut HelperMemo,
) -> bool {
    site.invocation() == InvocationKind::Call
        && local_targets(env.file, site)
            .into_iter()
            .filter(|&target| !discarded_generator(env, call, target))
            .any(|target| {
                *memo.entry((target, cutoff)).or_insert_with(|| {
                    reaches_publisher(env, target, cutoff, sites_by_caller, calls_by_key)
                })
            })
}

pub(in super::super) fn reaches_publisher<H: TransactionRuleHost>(
    env: &FileEnv<'_, H>,
    root: CallableId,
    cutoff: WriteCutoff,
    sites_by_caller: &FxHashMap<CallableId, Vec<&H::Site>>,
    calls_by_key: &FxHashMap<super::CallKey<'_>, Vec<&ValueCall>>,
) -> bool {
    let mut pending = vec![root];
    let mut visited = FxHashSet::default();
    while let Some(owner) = pending.pop() {
        if !visited.insert(owner) {
            continue;
        }
        if env
            .file_facts
            .value_flow
            .callbacks
            .escapes
            .get(&Some(owner))
            .into_iter()
            .flatten()
            .any(|escape| {
                escape.opaque || callback_publishes(env, &escape.value, cutoff, &mut pending)
            })
        {
            return true;
        }
        for site in sites_by_caller.get(&owner).into_iter().flatten() {
            let call = calls_by_key.get(&site_key(*site)).and_then(|calls| {
                calls
                    .iter()
                    .copied()
                    .find(|call| call.context == Some(owner))
            });
            if let Some(call) = call.filter(|call| call.bound) {
                if argument_escapes(env, call, &[], cutoff, &mut pending) {
                    return true;
                }
                continue;
            }
            if inspect_site(env, *site, call, owner, cutoff, &mut pending) {
                return true;
            }
        }
    }
    false
}

fn inspect_site<H: TransactionRuleHost>(
    env: &FileEnv<'_, H>,
    site: &H::Site,
    call: Option<&ValueCall>,
    owner: CallableId,
    cutoff: WriteCutoff,
    pending: &mut Vec<CallableId>,
) -> bool {
    for candidate in site.targets() {
        if let KnownTargetRef::ModuleExport {
            specifier,
            export_path,
            ..
        } = candidate.target
        {
            let publisher = match reexports::follow_export(
                env.ctx,
                env.file,
                specifier,
                export_path,
                &|m, e| env.ctx.targets.publishers.contains(&(m, e)),
            ) {
                ResolvedApi::Target(..) => true,
                ResolvedApi::Unanalyzable => reexports::reaches_module(
                    env.ctx,
                    env.file,
                    specifier,
                    Some(export_path),
                    &env.ctx.targets.publisher_modules,
                ),
                ResolvedApi::Other => false,
            };
            if publisher {
                return true;
            }
        }
        pending.extend(
            candidate
                .symbol_node
                .and_then(|node| local_node(env.file, node))
                .filter(|&target| !discarded_generator(env, call, target)),
        );
    }
    if let Some(call) = call {
        if site.invocation() == InvocationKind::Construct
            && builtins_env::is_promise_constructor(env, call)
        {
            return builtins_env::has_dynamic_member_argument(env, call, 0)
                || !builtins_env::callback_argument(env, call, 0)
                    .is_some_and(|arg| collect_promise_executors(arg, pending));
        }
        if matches!(site.target_kind(), CallTargetKind::Unknown)
            && unresolved_import_reaches_publisher(env, &call.callee)
        {
            return true;
        }
        let builtin = match site.target_kind() {
            CallTargetKind::Global { name } => builtins::global_target_callbacks(name),
            CallTargetKind::Unknown => classify_builtin_site(env, site, call, owner, 0),
            _ => None,
        };
        if builtin.is_some_and(|builtin| {
            builtin.callbacks.iter().any(|&slot| {
                call.spread_at.is_some_and(|spread| spread <= slot)
                    || builtins_env::has_dynamic_member_argument(env, call, slot)
                    || builtins_env::callback_argument(env, call, slot)
                        .is_some_and(|argument| unproven_member_callback(env, argument, cutoff))
            })
        }) || argument_escapes(env, call, &[], cutoff, pending)
        {
            return true;
        }
    }
    site.alternatives()
        .iter()
        .any(|alt| inspect_site(env, alt, call, owner, cutoff, pending))
}

#[cfg(test)]
#[path = "scoped_helpers_tests.rs"]
mod tests;
