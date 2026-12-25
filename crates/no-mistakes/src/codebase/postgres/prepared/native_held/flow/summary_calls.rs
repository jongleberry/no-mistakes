//! What the calls and queries of a helper add to its summary.
use super::super::model::CallIr;
use super::calls::resolve_call_arg;
use super::state::{HelperSummary, ParamKey};
use super::summary_state::SummaryState;
use std::collections::{BTreeMap, BTreeSet};

/// Records a query on `pool`. Where a new variable of unknown value hides the one with the pool, a
/// caller that holds a connection from that pool cannot be proven safe.
pub(super) fn summarize_query(pool: &str, st: &SummaryState, out: &mut HelperSummary) {
    if let Some(keys) = st.aliases.get(pool) {
        record_keys(keys, &st.held_keys(), out);
    } else if let Some(keys) = st.hidden.get(pool).filter(|_| !st.deferred.running) {
        out.unproven_pools.extend(keys.iter().cloned());
    }
}

pub(super) fn record_keys(
    keys: &BTreeSet<ParamKey>,
    held: &BTreeSet<ParamKey>,
    out: &mut HelperSummary,
) {
    for key in keys {
        out.pool_params.insert(key.clone());
        for h in held {
            out.internal_pool_pairs.insert((h.clone(), key.clone()));
        }
    }
}

pub(super) fn summarize_call(
    call: &CallIr,
    st: &SummaryState,
    known: &BTreeMap<String, HelperSummary>,
    out: &mut HelperSummary,
) {
    out.note_external(call);
    let Some(name) = &call.local_name else {
        return;
    };
    let Some(callee) = known.get(name) else {
        if call.external_modules.is_empty() {
            let passes_pool = call
                .passed_names()
                .any(|name| st.aliases.contains_key(name));
            out.has_unresolved |= passes_pool || !st.deferred.running;
        }
        return;
    };
    let held = st.held_keys();
    for key in &callee.pool_params {
        if let Some(pkeys) = resolve_call_arg(call, key).and_then(|a| st.aliases.get(a)) {
            record_keys(pkeys, &held, out);
        }
    }
    for key in &callee.unproven_pools {
        if let Some(pkeys) = resolve_call_arg(call, key).and_then(|a| st.aliases.get(a)) {
            out.unproven_pools.extend(pkeys.iter().cloned());
        }
    }
    for (k1, k2) in &callee.internal_pool_pairs {
        let p1s = resolve_call_arg(call, k1).and_then(|a| st.aliases.get(a));
        let p2s = resolve_call_arg(call, k2).and_then(|a| st.aliases.get(a));
        if let (Some(p1s), Some(p2s)) = (p1s, p2s) {
            for p1 in p1s {
                for p2 in p2s {
                    out.internal_pool_pairs.insert((p1.clone(), p2.clone()));
                }
            }
        }
    }
    extend_unique(&mut out.request_modules, &callee.request_modules);
    extend_unique(&mut out.other_modules, &callee.other_modules);
    out.package_io
        .extend(callee.package_io.clone().for_callers(&st.deferred));
    out.has_unresolved |= callee.has_unresolved;
}

pub(super) fn extend_unique(dst: &mut Vec<String>, items: &[String]) {
    for item in items {
        if !dst.contains(item) {
            dst.push(item.clone());
        }
    }
}
