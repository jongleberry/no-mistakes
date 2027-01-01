use super::super::{traces::Reach, traces::SinkMap, EffectCheck, NodeId, ResolvedCallSite, Sinks};
use super::RecursionVerdict;
use no_mistakes_core::codebase::dependencies::extract::{
    RecursionFacts, RecursiveCallFacts, Retry,
};
use no_mistakes_core::fx::FxHashMap;
use std::collections::BTreeMap;

pub(super) struct PassCheck<'a> {
    pub ctx: &'a EffectCheck<'a>,
    pub configured_sinks: &'a Sinks<'a>,
    pub sccs: &'a FxHashMap<NodeId, usize>,
    pub excluded: &'a [NodeId],
    pub reachable: &'a BTreeMap<NodeId, Option<Reach>>,
}

pub(super) fn self_target<'a>(
    pass: &PassCheck<'_>,
    site: &'a ResolvedCallSite,
    caller_scc: usize,
    cf: &RecursiveCallFacts,
) -> Option<&'a NodeId> {
    let owner_id = cf.enclosing_owner?;
    let mut targets = site.target_nodes().filter(|t| {
        pass.excluded.binary_search(t).is_err() && pass.sccs.get(*t) == Some(&caller_scc)
    });
    let target = targets.next()?;
    if targets.next().is_some() {
        return None;
    }
    matches!(target, NodeId::Symbol {file, callable_id: Some(id), ..}
        if file.as_ref() == site.file.as_ref() && *id == owner_id)
    .then_some(target)
}

pub(super) fn sink_runs_on_pass(
    pass: &PassCheck<'_>,
    site: &ResolvedCallSite,
    cf: &RecursiveCallFacts,
    rec_facts: Option<&RecursionFacts>,
    owner: &NodeId,
    sinks: &SinkMap<'_>,
) -> bool {
    let early_returns = rec_facts
        .and_then(|rf| {
            cf.enclosing_owner
                .and_then(|owner_id| rf.early_return_spans.get(&owner_id))
        })
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    if early_returns.is_empty() {
        return true;
    }
    let Some((owner_start, owner_end)) = cf.owner_span else {
        return true;
    };
    // Stop helper traces at re-entry. A transaction wrapper may reach the
    // write only by returning through its callback on the next pass.
    let mut excluded = pass.excluded.to_vec();
    excluded.push(owner.clone());
    pass.ctx
        .graph
        .call_sites_in_file(&site.file)
        .iter()
        .any(|other| {
            if other.offset == site.offset
                || other.offset < owner_start
                || other.offset >= owner_end
            {
                return false;
            }
            if early_returns
                .iter()
                .any(|&(start, end)| (start..end).contains(&site.offset) && other.offset >= end)
            {
                return false;
            }
            let in_other_early_return = early_returns.iter().any(|(er_start, er_end)| {
                let other_inside = *er_start <= other.offset && other.offset < *er_end;
                other_inside && *er_end <= site.offset
            });
            if in_other_early_return {
                return false;
            }
            pass.configured_sinks.match_site(other).is_some()
                || other.target_nodes().any(|t| {
                    if !pass.reachable.get(t).is_some_and(Option::is_some) {
                        return false;
                    }
                    if pass.sccs.get(t) != pass.sccs.get(owner) {
                        return true;
                    }
                    super::traces::reachable(
                        pass.ctx.graph,
                        std::slice::from_ref(t),
                        sinks,
                        &excluded,
                    )
                    .get(t)
                    .is_some_and(Option::is_some)
                })
        })
}

pub(super) fn only_page_read(
    pass: &PassCheck<'_>,
    site: &ResolvedCallSite,
    cf: &RecursiveCallFacts,
    sinks: &SinkMap<'_>,
    caller: &NodeId,
    read: u32,
) -> bool {
    let Some((start, end)) = cf.owner_span else {
        return false;
    };
    sinks
        .get(caller)
        .is_some_and(|list| !list.is_empty() && list.iter().all(|(s, _)| s.offset == read))
        && !pass
            .ctx
            .graph
            .call_sites_in_file(&site.file)
            .iter()
            .any(|other| {
                (start..end).contains(&other.offset)
                    && other.offset != read
                    && other.offset != site.offset
                    && (pass.configured_sinks.match_site(other).is_some()
                        || other
                            .target_nodes()
                            .any(|t| pass.reachable.get(t).is_some_and(Option::is_some)))
            })
}

pub(super) fn classify(cf: &RecursiveCallFacts, single: bool) -> RecursionVerdict {
    match cf.retry {
        Retry::Unguarded | Retry::Enabled => RecursionVerdict::Repeating,
        Retry::Disabled if single => RecursionVerdict::OnceOnly,
        Retry::Disabled | Retry::Unknown => RecursionVerdict::Unanalyzable(
            "the guard or other recursive calls leave repetition uncertain".to_owned(),
        ),
    }
}
