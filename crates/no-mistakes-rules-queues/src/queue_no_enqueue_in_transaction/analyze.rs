use super::callbacks::CallbackWalk;
use super::callbacks_deferred::CallbackContext;
use super::host::TransactionRuleHost;
use super::options::Targets;
use super::receivers::{
    invalidated_locals, nested_member_writes, structural_params, written_members, FileEnv,
};
use super::reexports;
pub(super) use super::targets::{
    any_candidate_matches, exact_target, is_ambiguous, site_key, CallKey,
};
use super::transactions::collect_boundaries;
use crate::call_graph::CallSiteView;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use no_mistakes_ts_facts::extract::{
    CallableId, ImportedBinding, InvocationKind, ValueCall, ValueExpression,
};
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use std::path::Path;

pub(super) struct Context<'a, H> {
    pub(super) root: &'a Path,
    pub(super) message_prefix: Option<&'a str>,
    pub(super) policy: Unanalyzable,
    pub(super) targets: &'a Targets<'a>,
    pub(super) host: &'a H,
}

pub(super) fn check_file<H: TransactionRuleHost>(
    ctx: &Context<'_, H>,
    file: &Path,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let Some(file_facts) = ctx.host.clean_file_facts(file) else {
        return;
    };
    let sites = ctx.host.call_sites_in_file(file);
    let flow = file_facts.value_flow;
    let imports: FxHashMap<&str, &ImportedBinding> = file_facts
        .imported_bindings
        .iter()
        .chain(flow.commonjs_imported_bindings.iter())
        .filter(|b| !b.is_type_only)
        .map(|b| (b.local.as_str(), b))
        .collect();
    let mut calls_by_key: FxHashMap<CallKey<'_>, Vec<&ValueCall>> = FxHashMap::default();
    let mut calls_by_span: FxHashMap<(u32, u32), &ValueCall> = FxHashMap::default();
    for call in &flow.calls {
        calls_by_key
            .entry((call.offset, call.source_callee.as_str()))
            .or_default()
            .push(call);
        calls_by_span.insert((call.offset, call.end), call);
    }
    let mut sites_by_key: FxHashMap<CallKey<'_>, Vec<&H::Site>> = FxHashMap::default();
    let mut sites_by_caller: FxHashMap<CallableId, Vec<&H::Site>> = FxHashMap::default();
    let mut construct_offsets = FxHashSet::default();
    for site in sites {
        sites_by_key.entry(site_key(site)).or_default().push(site);
        if site.invocation() == InvocationKind::Construct {
            construct_offsets.insert(site.offset());
        }
        if matches!(
            site.invocation(),
            InvocationKind::Call | InvocationKind::Construct
        ) && !flow.deferred_calls.contains(&site.offset())
        {
            if let Some(caller) = site.caller_id() {
                sites_by_caller.entry(caller).or_default().push(site);
            }
        }
    }
    let builtin_construct_offsets = flow
        .calls
        .iter()
        .filter(|c| {
            construct_offsets.contains(&c.offset)
                && matches!(&c.callee,
                    ValueExpression::Named { name, scope: None, .. }
                        if !imports.contains_key(name.as_str())
                            && super::builtins::is_builtin_constructor(name))
        })
        .map(|c| c.offset)
        .collect();
    let boundaries = collect_boundaries(
        ctx,
        file,
        sites,
        &calls_by_key,
        &imports,
        file_facts,
        diagnostics,
    );
    let tx_callbacks = &boundaries.callbacks;
    let scoped_handle_calls = boundaries
        .handles
        .iter()
        .flat_map(|handle| handle.method_calls.iter().copied())
        .collect();
    let array_returns = super::receivers::array_returns(flow);
    let env = FileEnv {
        ctx,
        file,
        file_facts,
        imports,
        calls_by_span,
        sites_by_key,
        single_uses: super::receivers::single_uses(file_facts, &array_returns),
        array_returns,
        builtin_construct_offsets,
        params: flow
            .parameters
            .iter()
            .filter(|p| p.invalidated_at.is_none())
            .map(|p| (p.scope, p.name.as_str()))
            .collect(),
        promise_settler_params: flow
            .parameters
            .iter()
            .filter(|p| p.index < 2 && p.projection.is_empty() && p.invalidated_at.is_none())
            .map(|p| (p.owner, p.scope, p.name.as_str()))
            .collect(),
        callback_params: flow
            .parameters
            .iter()
            .filter(|p| tx_callbacks.contains(&p.owner) && p.invalidated_at.is_none())
            .map(|p| (p.owner, p.scope, p.name.as_str()))
            .collect(),
        publisher_typed_params: reexports::publisher_typed_params(ctx, file, file_facts),
        local_bindings: flow
            .bindings
            .iter()
            .filter(|b| b.immutable && b.invalidated_at.is_none())
            .map(|b| ((b.scope, b.name.as_str()), &b.value))
            .collect(),
        local_callables: file_facts
            .callable_bindings
            .iter()
            .map(|(scope, name, id)| ((*scope, name.as_str()), *id))
            .collect(),
        structural_params: structural_params(&flow.parameters),
        invalidated_locals: invalidated_locals(flow, file_facts.callable_binding_declared_at),
        written_members: written_members(flow),
        nested_member_writes: nested_member_writes(flow),
        scoped_handle_calls,
    };
    super::scoped::check(
        &env,
        sites,
        flow,
        &boundaries.handles,
        &calls_by_key,
        &sites_by_caller,
        diagnostics,
    );
    let mut walk = CallbackWalk {
        visited: tx_callbacks
            .iter()
            .copied()
            .map(|cb| (cb, CallbackContext::ordinary(cb)))
            .collect(),
        worklist: tx_callbacks
            .iter()
            .map(|&cb| (cb, CallbackContext::ordinary(cb)))
            .collect(),
        reported: FxHashSet::default(),
        defer_async: false,
        diagnostics,
    };
    super::analyze_callback::drain_callbacks(
        &env,
        &calls_by_key,
        &sites_by_caller,
        None,
        &mut walk,
        &mut FxHashMap::default(),
    );
}
