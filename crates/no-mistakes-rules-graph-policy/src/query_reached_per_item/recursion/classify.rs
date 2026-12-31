use super::super::{traces::Reach, traces::SinkMap, EffectCheck, NodeId, ResolvedCallSite, Sinks};
use super::RecursionVerdict;
use no_mistakes_core::codebase::dependencies::extract::{
    ExclusiveBranch, RecursiveArgProof, RecursiveCallFacts,
};
use std::collections::BTreeMap;

#[allow(clippy::too_many_arguments)]
pub(super) fn sink_runs_on_pass(
    ctx: &EffectCheck<'_>,
    site: &ResolvedCallSite,
    caller: &NodeId,
    caller_scc: usize,
    cf: &RecursiveCallFacts,
    configured_sinks: &Sinks<'_>,
    sccs: &no_mistakes_core::fx::FxHashMap<NodeId, usize>,
    reachable: &BTreeMap<NodeId, Option<Reach>>,
) -> bool {
    let Some(branch) = &cf.exclusive_branch else {
        return true;
    };
    let Some((owner_start, owner_end)) = cf.owner_span else {
        return true;
    };
    // If another node in the same SCC (other than `caller`) reaches a sink, the
    // cycle executes a sink on that other function's pass.
    let other_scc_node_reaches_sink = site.target_nodes().any(|t| {
        t != caller
            && sccs.get(t) == Some(&caller_scc)
            && reachable.get(t).and_then(|r| r.as_ref()).is_some()
    });
    if other_scc_node_reaches_sink {
        return true;
    }
    // Otherwise check whether any sink-reaching call in the enclosing owner can
    // execute on the same pass as this branch.
    ctx.graph
        .call_sites_in_file(&site.file)
        .iter()
        .any(|other| {
            if other.offset == site.offset
                || other.offset < owner_start
                || other.offset >= owner_end
            {
                return false;
            }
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
            configured_sinks.match_site(other).is_some()
                || other
                    .target_nodes()
                    .any(|t| reachable.get(t).and_then(|r| r.as_ref()).is_some())
        })
}

pub(super) fn classify(
    ctx: &EffectCheck<'_>,
    call_facts: Option<&RecursiveCallFacts>,
    capped_read_offset: Option<u32>,
    sinks: &SinkMap<'_>,
    caller: &NodeId,
) -> RecursionVerdict {
    if let Some(cf) = call_facts {
        if cf.has_spread_arg && !cf.guards.is_empty() {
            return RecursionVerdict::Unanalyzable(
                "spread arguments prevent proving whether the guarded self-call repeats".to_owned(),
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
