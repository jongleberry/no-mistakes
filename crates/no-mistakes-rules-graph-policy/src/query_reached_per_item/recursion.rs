mod classify;
mod emit;

use super::{
    exempt, source_node,
    traces::{self, select_transitive_reach, Pending, Reach, SinkMap},
    EffectCheck, NodeId, ResolvedCallSite, Sinks, TsFactLookup,
};
use no_mistakes_core::fx::FxHashSet;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub(super) enum RecursionVerdict {
    Repeating,
    OnceOnly,
    CappedCursorPageRead,
    Unanalyzable(String),
}

pub(super) fn check_recursion(
    ctx: &EffectCheck<'_>,
    kind: &str,
    configured_sinks: &Sinks<'_>,
    sinks: &SinkMap<'_>,
    excluded: &[NodeId],
    reported_offsets: &mut BTreeSet<(PathBuf, u32)>,
    findings: &mut Vec<Pending>,
) {
    let effect = &ctx.config.effects[kind];
    let excluded_set: FxHashSet<&NodeId> = excluded.iter().collect();
    let sccs = ctx.graph.call_sccs_excluding(&excluded_set);
    if sccs.is_empty() {
        return;
    }

    let mut cyclic_sites: Vec<(&ResolvedCallSite, NodeId, usize)> = Vec::new();
    let mut cycle_nodes: Vec<NodeId> = Vec::new();
    for site in ctx.graph.resolved_call_sites() {
        if !ctx.filter.is_match(&site.file)
            || site.caller_id.is_none()
            || reported_offsets.contains(&(site.file.to_path_buf(), site.offset))
            || ctx.graph.skips_all_binding_calls(site)
            || exempt(effect, &site.source_callee)
        {
            continue;
        }
        let caller = source_node(site);
        if excluded.binary_search(&caller).is_ok() {
            continue;
        }
        let Some(&caller_scc) = sccs.get(&caller) else {
            continue;
        };
        let in_same_scc = site.target_nodes().any(|target| {
            excluded.binary_search(target).is_err() && sccs.get(target) == Some(&caller_scc)
        });
        if !in_same_scc {
            continue;
        }
        cycle_nodes.push(caller.clone());
        for target in site.target_nodes() {
            if excluded.binary_search(target).is_err() && sccs.get(target) == Some(&caller_scc) {
                cycle_nodes.push(target.clone());
            }
        }
        cyclic_sites.push((site, caller, caller_scc));
    }
    if cyclic_sites.is_empty() {
        return;
    }
    cycle_nodes.sort();
    cycle_nodes.dedup();
    let reachable = traces::reachable(ctx.graph, &cycle_nodes, sinks, excluded);

    let message = ctx.application.with_message(
        "recursive call reaches a configured effect sink; batch the traversal, replace recursion with a single set-based query, or add a justified suppression"
            .to_owned(),
    );

    // First pass: classify each cyclic site and discard edges that are provably once-only.
    // Removing a once-only back-edge can break a wrapper cycle (for example
    // `fn -> withTx -> callback -> fn` where the callback call is once-only).
    let mut surviving: Vec<(&ResolvedCallSite, NodeId, usize, Reach, RecursionVerdict)> =
        Vec::new();
    let mut live_edges: BTreeMap<NodeId, Vec<NodeId>> = BTreeMap::new();
    for (site, caller, caller_scc) in cyclic_sites {
        let Some(reach) =
            select_reach_for_site(site, &caller, caller_scc, &sccs, excluded, &reachable)
        else {
            continue;
        };
        let rec_facts = ctx
            .facts
            .get_ts_facts(&site.file)
            .map(|f| &f.recursion_facts);
        let call_facts = rec_facts.and_then(|rf| rf.call_facts.get(&site.offset));
        let capped_offset =
            rec_facts.and_then(|rf| rf.recursive_capped_cursor_calls.get(&site.offset).copied());
        let verdict = classify::classify(ctx, call_facts, capped_offset, sinks, &caller);
        if matches!(verdict, RecursionVerdict::OnceOnly) {
            continue;
        }
        if let Some(cf) = call_facts {
            if !classify::sink_runs_on_pass(
                ctx,
                site,
                &caller,
                caller_scc,
                cf,
                configured_sinks,
                &sccs,
                &reachable,
            ) {
                continue;
            }
        }
        for target in site.target_nodes() {
            if excluded.binary_search(target).is_err() && sccs.get(target) == Some(&caller_scc) {
                live_edges
                    .entry(caller.clone())
                    .or_default()
                    .push(target.clone());
            }
        }
        surviving.push((site, caller, caller_scc, reach, verdict));
    }

    for (site, caller, caller_scc, reach, verdict) in surviving {
        let still_cyclic = site.target_nodes().any(|target| {
            excluded.binary_search(target).is_err()
                && sccs.get(target) == Some(&caller_scc)
                && can_reach(&live_edges, target, &caller)
        });
        if !still_cyclic {
            continue;
        }
        match verdict {
            RecursionVerdict::OnceOnly | RecursionVerdict::CappedCursorPageRead => continue,
            RecursionVerdict::Unanalyzable(detail) => {
                emit::emit_unanalyzable(ctx, site, &detail, findings);
            }
            RecursionVerdict::Repeating => {
                emit::emit_repeating(
                    ctx,
                    site,
                    kind,
                    &message,
                    &reach,
                    reported_offsets,
                    findings,
                );
            }
        }
    }
}

fn can_reach(edges: &BTreeMap<NodeId, Vec<NodeId>>, start: &NodeId, goal: &NodeId) -> bool {
    if start == goal {
        return true;
    }
    let mut visited: FxHashSet<&NodeId> = FxHashSet::default();
    let mut stack = vec![start];
    visited.insert(start);
    while let Some(node) = stack.pop() {
        let Some(neighbors) = edges.get(node) else {
            continue;
        };
        for next in neighbors {
            if next == goal {
                return true;
            }
            if visited.insert(next) {
                stack.push(next);
            }
        }
    }
    false
}

fn select_reach_for_site(
    site: &ResolvedCallSite,
    caller: &NodeId,
    caller_scc: usize,
    sccs: &no_mistakes_core::fx::FxHashMap<NodeId, usize>,
    excluded: &[NodeId],
    reachable: &BTreeMap<NodeId, Option<Reach>>,
) -> Option<Reach> {
    let target_reach = select_transitive_reach(
        &site.file,
        site.target_nodes()
            .filter(|t| sccs.get(*t) == Some(&caller_scc)),
        excluded,
        reachable,
    );
    target_reach.or_else(|| reachable.get(caller).cloned().flatten())
}
