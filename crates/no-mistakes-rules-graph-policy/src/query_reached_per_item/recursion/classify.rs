use super::super::{traces::Reach, traces::SinkMap, EffectCheck, NodeId, ResolvedCallSite, Sinks};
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

// A single graph node can still have an unresolved alternative.
pub(super) fn known_target(site: &ResolvedCallSite) -> Option<&NodeId> {
    if site.line == 0 || site.has_unknown_target() || site.target_nodes().len() != 1 {
        return None;
    }
    if site.targets().any(|candidate| candidate.node.is_none()) {
        return None;
    }
    site.target_nodes().next().filter(|node| {
        matches!(
            node,
            NodeId::Symbol {
                callable_id: Some(_),
                ..
            }
        )
    })
}

pub(super) fn owns(site: &ResolvedCallSite, cf: &RecursiveCallFacts, node: &NodeId) -> bool {
    matches!(node, NodeId::Symbol {file, callable_id: Some(id), ..}
        if file.as_ref() == site.file.as_ref() && Some(*id) == cf.enclosing_owner)
}

pub(super) fn proven_edge<'a>(
    site: &ResolvedCallSite,
    target: Option<&'a NodeId>,
    caller: &NodeId,
    facts: Option<&RecursiveCallFacts>,
) -> Option<&'a NodeId> {
    let cf = facts?;
    let target = target?;
    if !owns(site, cf, caller) {
        return None;
    }
    match cf.retry {
        Retry::Unguarded => Some(target),
        Retry::Enabled if target == caller => Some(target),
        _ => None,
    }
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
