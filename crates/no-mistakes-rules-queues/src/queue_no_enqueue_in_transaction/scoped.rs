use super::analyze::{exact_target, site_key, CallKey};
use super::analyze_callback::drain_callbacks;
use super::callbacks::CallbackWalk;
use super::callbacks_deferred::CallbackContext;
use super::host::TransactionRuleHost;
use super::receivers::FileEnv;
use super::reexports::{self, ResolvedApi};
use super::scoped_callbacks::{self, SynchronousCallbacks};
use super::scoped_candidates;
use super::scoped_escapes::{self, is_owned_handle_call, EscapeChecks};
use crate::call_graph::{CallSiteView, CallTargetKind};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_ts_facts::extract::{CallableId, InvocationKind, ValueCall, ValueFlowFacts};
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};

#[path = "scoped_helpers.rs"]
pub(super) mod helpers;

pub(super) struct Lifetime<'a> {
    owner: Option<CallableId>,
    start: u32,
    end: u32,
    pub(super) method_calls: &'a FxHashSet<(u32, u32)>,
}

pub(super) fn lifetime<'a>(
    flow: &'a ValueFlowFacts,
    direct: Option<&ValueCall>,
    synchronous_callbacks: &SynchronousCallbacks,
) -> Result<Lifetime<'a>, &'static str> {
    let Some(handle) =
        direct.and_then(|call| flow.scoped_handles.starts.get(&(call.offset, call.end)))
    else {
        return Err("transaction handle initializer is not a direct begin call assigned to a single local binding; bind the imported call directly");
    };
    if handle.uncertain {
        return Err("transaction handle escapes or may close outside the straight-line scope; keep the handle local and await commit or rollback directly");
    }
    let end = match handle.close {
        Some((_, end)) => end,
        None if handle.using => handle.scope_end,
        None => return Err("transaction handle has no proven commit or rollback before this scope ends; await commit or rollback directly or use await using"),
    };
    scoped_callbacks::validate_captures(handle, end, synchronous_callbacks)?;
    Ok(Lifetime {
        owner: handle.owner,
        start: handle.after_begin,
        end,
        method_calls: &handle.method_calls,
    })
}

pub(super) fn check<H: TransactionRuleHost>(
    env: &FileEnv<'_, H>,
    sites: &[H::Site],
    flow: &ValueFlowFacts,
    lifetimes: &[Lifetime<'_>],
    calls_by_key: &FxHashMap<CallKey<'_>, Vec<&ValueCall>>,
    sites_by_caller: &FxHashMap<CallableId, Vec<&H::Site>>,
    diagnostics: &mut AnalysisDiagnostics,
) {
    if lifetimes.is_empty() {
        return;
    }
    let mut candidates = FxHashMap::default();
    let mut escaped_calls = FxHashSet::default();
    let mut stored_spans = Vec::new();
    let mut helper_publishes = FxHashMap::default();
    let mut visited = FxHashSet::default();
    let mut walk = CallbackWalk {
        visited: FxHashSet::default(),
        worklist: Vec::new(),
        reported: FxHashSet::default(),
        defer_async: true,
        diagnostics,
    };
    let escapes = EscapeChecks {
        env,
        sites_by_caller,
        calls_by_key,
    };
    for lifetime in lifetimes {
        walk.visited.clear();
        let cutoff = Some((lifetime.owner, lifetime.end));
        escapes.storage(
            lifetime.owner,
            lifetime.start..lifetime.end,
            cutoff,
            &mut walk,
            &mut helper_publishes,
            |(start, end)| stored_spans.push((start, end, lifetime.owner)),
        );
        let tx_owner = lifetime.owner.unwrap_or(CallableId(u32::MAX));
        let context = CallbackContext::ordinary(tx_owner);
        let start = sites.partition_point(|site| site.offset() < lifetime.start);
        let end = sites.partition_point(|site| site.offset() < lifetime.end);
        for site in &sites[start..end] {
            if !matches!(
                site.invocation(),
                InvocationKind::Call | InvocationKind::Construct
            ) || site
                .caller_id()
                .is_some_and(|caller| walk.visited_in_transaction(caller, tx_owner))
            {
                continue;
            }
            let key = site_key(site);
            let call = calls_by_key
                .get(&key)
                .and_then(|calls| calls.iter().find(|call| call.context == site.caller_id()))
                .copied();
            let owned_method = call.is_some_and(|call| is_owned_handle_call(env, call, 0));
            let same_execution =
                site.caller_id() == lifetime.owner && !flow.deferred_calls.contains(&site.offset());
            if same_execution {
                if let Some(call) = call {
                    let builtin =
                        scoped_escapes::followed_builtin(env, site, call, context, owned_method);
                    if !scoped_escapes::is_stored_operation(&stored_spans, site, Some(call))
                        && !scoped_candidates::ambiguous_publisher(env, site)
                        && escapes.arguments(call, builtin, cutoff, &mut helper_publishes)
                    {
                        walk.report_unanalyzable(env, site, scoped_escapes::ARGUMENT);
                        escaped_calls.insert(key);
                    }
                    if let Some(builtin) = builtin {
                        walk.inspect_builtin(env, site, call, builtin, context);
                        drain_callbacks(
                            env,
                            calls_by_key,
                            sites_by_caller,
                            cutoff,
                            &mut walk,
                            &mut helper_publishes,
                        );
                        continue;
                    }
                }
            }
            if site.invocation() != InvocationKind::Call || call.is_some_and(|call| call.bound) {
                continue;
            }
            if let Some(api) = exact_target(site) {
                match reexports::follow_export(
                    env.ctx,
                    site.file(),
                    api.0,
                    api.1,
                    &|module, export| env.ctx.targets.publishers.contains(&(module, export)),
                ) {
                    ResolvedApi::Target(module, export) if same_execution => {
                        candidates.insert(key, (site, Some((module, export))));
                    }
                    ResolvedApi::Target(_, _) | ResolvedApi::Unanalyzable => {
                        candidates.entry(key).or_insert((site, None));
                    }
                    ResolvedApi::Other => {}
                }
            } else if site.target_kind() == CallTargetKind::Unknown {
                if !owned_method {
                    candidates.entry(key).or_insert((site, None));
                }
            } else if (same_execution
                && helpers::may_call_publisher(
                    env,
                    site,
                    call,
                    cutoff,
                    sites_by_caller,
                    calls_by_key,
                    &mut helper_publishes,
                ))
                || scoped_candidates::ambiguous_publisher(env, site)
            {
                candidates.entry(key).or_insert((site, None));
            }
        }
        visited.extend(walk.visited.iter().map(|&(caller, _)| caller));
    }
    scoped_candidates::report(
        env,
        walk.diagnostics,
        candidates.into_values().filter(|(site, api)| {
            api.is_some()
                || (!escaped_calls.contains(&site_key(*site))
                    && !scoped_escapes::is_stored_operation(&stored_spans, *site, None)
                    && !site
                        .caller_id()
                        .is_some_and(|caller| visited.contains(&caller)))
        }),
    );
}
