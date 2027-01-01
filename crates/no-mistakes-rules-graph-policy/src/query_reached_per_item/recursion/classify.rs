use super::super::{traces::Reach, traces::SinkMap, EffectCheck, NodeId, ResolvedCallSite, Sinks};
use super::RecursionVerdict;
use no_mistakes_core::codebase::dependencies::extract::{
    ExclusiveBranch, RecursionFacts, RecursiveCallFacts,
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
    if cf.exclusive_branch.is_none() && early_returns.is_empty() {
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
            if let Some(branch) = &cf.exclusive_branch {
                let excluded_region = match branch {
                    ExclusiveBranch::EarlyReturn { branch_end, .. } => other.offset >= *branch_end,
                    ExclusiveBranch::IfElse {
                        other_start,
                        other_end,
                        ..
                    } => other.offset >= *other_start && other.offset < *other_end,
                };
                if excluded_region {
                    return false;
                }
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

// Each row tests an incoming argument list against every possible next site.
// A false conjunct rules out that destination. Unknowns never establish a transition.
fn enables(from: &RecursiveCallFacts, to: &RecursiveCallFacts) -> Option<bool> {
    let mut result = Some(true);
    for guard in &to.guards {
        let evaluation = from.arg_proofs.get(guard.param_index).and_then(|arg| {
            guard
                .kind
                .evaluate(guard.prop.as_ref().map_or(arg, |key| arg.prop(key)))
        });
        match evaluation {
            Some(false) => return Some(false),
            None => result = None,
            Some(true) => {}
        }
    }
    result
}

pub(super) fn classify(group: &[Option<&RecursiveCallFacts>]) -> RecursionVerdict {
    if group.iter().flatten().any(|cf| cf.has_spread_arg) {
        return RecursionVerdict::Unanalyzable(
            "spread arguments prevent proving whether the guarded self-call repeats".to_owned(),
        );
    }
    let mut disabled = true;
    let mut repeats = true;
    for from in group {
        let mut next = false;
        for to in group {
            let transition = from.zip(*to).and_then(|(a, b)| enables(a, b));
            disabled &= transition == Some(false);
            next |= transition == Some(true);
        }
        repeats &= next;
    }
    if disabled {
        RecursionVerdict::OnceOnly
    } else if repeats {
        RecursionVerdict::Repeating
    } else {
        RecursionVerdict::Unanalyzable(
            "guarded recursive call has an opaque argument so repetition cannot be proven"
                .to_owned(),
        )
    }
}
