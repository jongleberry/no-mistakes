mod classify;
mod emit;
mod reach;

use super::{
    exempt, source_node,
    traces::{self, select_transitive_reach, Pending, Reach, SinkMap},
    EffectCheck, NodeId, ResolvedCallSite, Sinks, TsFactLookup,
};
use no_mistakes_core::fx::FxHashSet;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

#[derive(Clone)]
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
        if site.caller_id.is_none()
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
    let reach_roots = reach::collect_reach_roots(ctx, &cyclic_sites, &cycle_nodes, excluded);
    let reachable = traces::reachable(ctx.graph, &reach_roots, sinks, excluded);
    let pass = classify::PassCheck {
        ctx,
        configured_sinks,
        sccs: &sccs,
        excluded,
        reachable: &reachable,
    };
    let message = ctx.application.with_message(
        "recursive call reaches a configured effect sink; batch the traversal, replace recursion with a single set-based query, or add a justified suppression"
            .to_owned(),
    );

    // Include every back edge, even when reporting is restricted to one file.
    let mut groups = BTreeMap::new();
    for (site, _, id) in &cyclic_sites {
        let facts = ctx
            .facts
            .get_ts_facts(&site.file)
            .and_then(|f| f.recursion_facts.call_facts.get(&site.offset))
            .filter(|cf| classify::self_target(&pass, site, *id, cf).is_some());
        for target in site.target_nodes().filter(|t| sccs.get(*t) == Some(id)) {
            groups
                .entry(target.clone())
                .or_insert_with(Vec::new)
                .push(facts);
        }
    }

    let mut verdicts = BTreeMap::new();
    // First pass: classify each cyclic site and discard edges that are provably once-only.
    let mut surviving = Vec::new();
    let mut live_edges: BTreeMap<NodeId, Vec<NodeId>> = BTreeMap::new();
    for (site, caller, caller_scc) in cyclic_sites {
        let Some(reach) =
            reach::select_reach_for_site(site, &caller, caller_scc, &sccs, excluded, &reachable)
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
        let mut verdict = RecursionVerdict::Repeating;
        if let Some((cf, owner)) = call_facts.and_then(|cf| {
            classify::self_target(&pass, site, caller_scc, cf).map(|owner| (cf, owner))
        }) {
            let group = &groups[owner];
            if group.len() == 1
                && !classify::sink_runs_on_pass(&pass, site, cf, rec_facts, owner, sinks)
            {
                continue;
            }
            if !cf.guards.is_empty() {
                verdict = verdicts
                    .entry(owner.clone())
                    .or_insert_with(|| classify::classify(group))
                    .clone();
            }
            if group.len() == 1
                && ctx.options.exempt_capped_cursor_page_reads
                && capped_offset.is_some_and(|offset| {
                    classify::only_page_read(&pass, site, cf, sinks, &caller, offset)
                })
            {
                verdict = RecursionVerdict::CappedCursorPageRead;
            }
        }
        if matches!(verdict, RecursionVerdict::OnceOnly) {
            continue;
        }
        // A wrapper cannot prove repetition through an uncertain back edge.
        // Keep the uncertain site itself for reporting through its policy.
        if matches!(verdict, RecursionVerdict::Unanalyzable(_)) {
            surviving.push((site, caller, caller_scc, reach, verdict));
            continue;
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
        if !ctx.filter.is_match(&site.file)
            || reported_offsets.contains(&(site.file.to_path_buf(), site.offset))
        {
            continue;
        }
        let still_cyclic = site.target_nodes().any(|target| {
            excluded.binary_search(target).is_err()
                && sccs.get(target) == Some(&caller_scc)
                && reach::can_reach(&live_edges, target, &caller)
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
