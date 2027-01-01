mod classify;
mod emit;
mod reach;

use super::{
    exempt, source_node,
    traces::{self, select_transitive_reach, Pending, Reach, SinkMap},
    EffectCheck, NodeId, Sinks, TsFactLookup,
};
use no_mistakes_core::codebase::dependencies::extract::Retry;
use no_mistakes_core::fx::FxHashSet;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub(super) fn check_recursion(
    ctx: &EffectCheck<'_>,
    kind: &str,
    configured_sinks: &Sinks<'_>,
    sinks: &SinkMap<'_>,
    excluded: &[NodeId],
    reported_offsets: &mut BTreeSet<(PathBuf, u32)>,
    findings: &mut Vec<Pending>,
) {
    let excluded_set: FxHashSet<&NodeId> = excluded.iter().collect();
    let sccs = ctx.graph.call_sccs_excluding(&excluded_set);
    if sccs.is_empty() {
        return;
    }

    let (cyclic_sites, cycle_nodes) = reach::cycle_sites(ctx, kind, excluded, &sccs);
    if cyclic_sites.is_empty() {
        return;
    }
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
        for target in site.target_nodes().filter(|t| sccs.get(*t) == Some(id)) {
            *groups.entry(target.clone()).or_insert(0usize) += 1;
        }
    }

    // First pass: classify each cyclic site and discard edges that are provably once-only.
    let mut surviving = Vec::new();
    let mut proven_edges: BTreeMap<NodeId, Vec<NodeId>> = BTreeMap::new();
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
        let known = classify::known_target(site);
        if let Some((cf, owner)) = call_facts
            .zip(known)
            .filter(|(cf, owner)| groups[*owner] == 1 && classify::owns(site, cf, owner))
        {
            if !classify::sink_runs_on_pass(&pass, site, cf, rec_facts, owner, sinks)
                || cf.retry == Retry::Disabled
                || (ctx.options.exempt_capped_cursor_page_reads
                    && capped_offset.is_some_and(|offset| {
                        classify::only_page_read(&pass, site, cf, sinks, &caller, offset)
                    }))
            {
                continue;
            }
        }
        // Keep uncertain edges in the possible cycle, but never use them to
        // prove that another site repeats. A parallel edge may have a different guard.
        let proven_target = classify::proven_edge(site, known, &caller, call_facts);
        if let Some(target) = proven_target {
            proven_edges
                .entry(caller.clone())
                .or_default()
                .push(target.clone());
        }
        for target in site.target_nodes() {
            if excluded.binary_search(target).is_err() && sccs.get(target) == Some(&caller_scc) {
                live_edges
                    .entry(caller.clone())
                    .or_default()
                    .push(target.clone());
            }
        }
        surviving.push((site, caller, caller_scc, reach, proven_target));
    }

    for (site, caller, caller_scc, reach, proven_target) in surviving {
        // Synthetic callback links connect the cycle but have no source line.
        if site.line == 0
            || !ctx.filter.is_match(&site.file)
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
        if proven_target.is_some_and(|target| reach::can_reach(&proven_edges, target, &caller)) {
            emit::emit_repeating(
                ctx,
                site,
                kind,
                &message,
                &reach,
                reported_offsets,
                findings,
            );
        } else {
            emit::emit_unanalyzable(
                ctx,
                site,
                "the cycle contains an uncertain guard, owner or target",
                findings,
            );
        }
    }
}
