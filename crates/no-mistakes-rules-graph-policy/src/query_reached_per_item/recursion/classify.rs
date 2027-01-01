use super::super::{traces::Reach, traces::SinkMap, EffectCheck, NodeId, ResolvedCallSite, Sinks};
use super::RecursionVerdict;
use no_mistakes_core::codebase::dependencies::extract::{
    ExclusiveBranch, RecursionFacts, RecursiveArgProof, RecursiveCallFacts,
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

pub(super) fn is_self_call(
    pass: &PassCheck<'_>,
    site: &ResolvedCallSite,
    caller_scc: usize,
    cf: &RecursiveCallFacts,
) -> bool {
    let Some(owner_id) = cf.enclosing_owner else {
        return false;
    };
    let mut targets = site
        .target_nodes()
        .filter(|t| {
            pass.excluded.binary_search(t).is_err() && pass.sccs.get(*t) == Some(&caller_scc)
        })
        .peekable();
    targets.peek().is_some()
        && targets.all(|t| {
            matches!(
                t,
                NodeId::Symbol {
                    file,
                    callable_id: Some(id),
                    ..
                } if file.as_ref() == site.file.as_ref() && *id == owner_id
            )
        })
}

pub(super) fn sink_runs_on_pass(
    pass: &PassCheck<'_>,
    site: &ResolvedCallSite,
    caller: &NodeId,
    caller_scc: usize,
    cf: &RecursiveCallFacts,
    rec_facts: Option<&RecursionFacts>,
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
    // If another node in the same SCC (other than `caller`) reaches a sink, the
    // cycle executes a sink on that other function's pass.
    let other_scc_node_reaches_sink = site.target_nodes().any(|t| {
        t != caller
            && pass.sccs.get(t) == Some(&caller_scc)
            && pass.reachable.get(t).and_then(|r| r.as_ref()).is_some()
    });
    if other_scc_node_reaches_sink {
        return true;
    }
    // Otherwise check whether any sink-reaching call in the enclosing owner can
    // execute on the same pass as this call.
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
                let site_inside = *er_start <= site.offset && site.offset < *er_end;
                other_inside && !site_inside
            });
            if in_other_early_return {
                return false;
            }
            pass.configured_sinks.match_site(other).is_some()
                || other
                    .target_nodes()
                    .any(|t| pass.reachable.get(t).and_then(|r| r.as_ref()).is_some())
        })
}

pub(super) fn classify(
    ctx: &EffectCheck<'_>,
    call_facts: Option<&RecursiveCallFacts>,
    self_call: bool,
    capped_read_offset: Option<u32>,
    sinks: &SinkMap<'_>,
    caller: &NodeId,
) -> RecursionVerdict {
    if self_call {
        if let Some(cf) = call_facts {
            if cf.has_spread_arg && !cf.guards.is_empty() {
                return RecursionVerdict::Unanalyzable(
                    "spread arguments prevent proving whether the guarded self-call repeats"
                        .to_owned(),
                );
            }
            // If any active guard is provably falsified by the recursive call's argument,
            // this self-call cannot re-enter the same guard and happens at most once.
            for guard in &cf.guards {
                if let Some(arg) = cf.arg_proofs.get(guard.param_index) {
                    let target_proof = match &guard.prop {
                        Some(prop) => arg.prop(prop),
                        None => arg,
                    };
                    if guard.kind.is_falsified_by(target_proof) {
                        return RecursionVerdict::OnceOnly;
                    }
                }
            }
            // If a once-only-shaped guard is active and its argument is opaque, we cannot
            // prove whether the self-call repeats; report as unanalyzable.
            if !cf.guards.is_empty() {
                let has_opaque_once_guard = cf.guards.iter().any(|guard| {
                    guard.kind.is_once_only_shaped()
                        && cf.arg_proofs.get(guard.param_index).is_none_or(|arg| {
                            let target_proof = match &guard.prop {
                                Some(prop) => arg.prop(prop),
                                None => arg,
                            };
                            matches!(target_proof, RecursiveArgProof::Opaque)
                        })
                });
                let any_satisfied = cf.guards.iter().any(|guard| {
                    cf.arg_proofs.get(guard.param_index).is_some_and(|arg| {
                        let target_proof = match &guard.prop {
                            Some(prop) => arg.prop(prop),
                            None => arg,
                        };
                        guard.kind.is_satisfied_by(target_proof)
                    })
                });
                if has_opaque_once_guard && !any_satisfied {
                    return RecursionVerdict::Unanalyzable(
                        "guarded recursive call has an opaque argument so repetition cannot be proven"
                            .to_owned(),
                    );
                }
            }
        }
    }
    if ctx.options.exempt_capped_cursor_page_reads {
        if let Some(read_offset) = capped_read_offset {
            let all_sinks_are_page_read = sinks
                .get(caller)
                .is_none_or(|list| list.iter().all(|(s, _)| s.offset == read_offset));
            if all_sinks_are_page_read {
                return RecursionVerdict::CappedCursorPageRead;
            }
        }
    }
    RecursionVerdict::Repeating
}
