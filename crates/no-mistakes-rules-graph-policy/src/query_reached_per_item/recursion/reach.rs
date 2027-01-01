use super::super::{EffectCheck, NodeId, ResolvedCallSite, TsFactLookup};
use no_mistakes_core::fx::FxHashSet;
use std::collections::BTreeMap;

/// Collect cycle nodes plus targets of calls inside cyclic owners that have
/// early returns or capped page reads, so `sink_may_run_on_pass` can tell whether
/// non-cyclic helper calls reach a sink.
pub(super) fn collect_reach_roots(
    ctx: &EffectCheck<'_>,
    cyclic_sites: &[(&ResolvedCallSite, NodeId, usize)],
    cycle_nodes: &[NodeId],
    excluded: &[NodeId],
) -> Vec<NodeId> {
    let mut reach_roots = cycle_nodes.to_vec();
    for (site, _, _) in cyclic_sites {
        let Some(rf) = ctx
            .facts
            .get_ts_facts(&site.file)
            .map(|f| &f.recursion_facts)
        else {
            continue;
        };
        let Some(cf) = rf.call_facts.get(&site.offset) else {
            continue;
        };
        let has_early = cf.enclosing_owner.is_some_and(|id| {
            rf.early_return_spans
                .get(&id)
                .is_some_and(|v| !v.is_empty())
        });
        if !has_early && !rf.recursive_capped_cursor_calls.contains_key(&site.offset) {
            continue;
        }
        let Some((owner_start, owner_end)) = cf.owner_span else {
            continue;
        };
        for other in ctx.graph.call_sites_in_file(&site.file) {
            if other.offset >= owner_start && other.offset < owner_end {
                for target in other.target_nodes() {
                    if excluded.binary_search(target).is_err() {
                        reach_roots.push(target.clone());
                    }
                }
            }
        }
    }
    reach_roots.sort();
    reach_roots.dedup();
    reach_roots
}

pub(super) fn can_reach(
    edges: &BTreeMap<NodeId, Vec<NodeId>>,
    start: &NodeId,
    goal: &NodeId,
) -> bool {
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

pub(super) fn cycle_sites<'a>(
    ctx: &'a EffectCheck<'_>,
    kind: &str,
    excluded: &[NodeId],
    sccs: &no_mistakes_core::fx::FxHashMap<NodeId, usize>,
) -> (Vec<(&'a ResolvedCallSite, NodeId, usize)>, Vec<NodeId>) {
    let effect = &ctx.config.effects[kind];
    let mut cyclic_sites: Vec<(&ResolvedCallSite, NodeId, usize)> = Vec::new();
    let mut cycle_nodes: Vec<NodeId> = Vec::new();
    for site in ctx.graph.resolved_call_sites() {
        if site.caller_id.is_none()
            || ctx.graph.skips_all_binding_calls(site)
            || super::exempt(effect, &site.source_callee)
        {
            continue;
        }
        let caller = super::source_node(site);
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
    cycle_nodes.sort();
    cycle_nodes.dedup();
    (cyclic_sites, cycle_nodes)
}

/// Verify both the final sink and every intermediate call in this particular
/// trace. A conditional shortcut must not supply evidence for another path.
pub(super) fn unconditional_path(
    graph: &super::super::DepGraph,
    facts: &super::super::CheckFactMap,
    path: &[NodeId],
    sink: &ResolvedCallSite,
) -> bool {
    let runs = |owner: &NodeId, site: &ResolvedCallSite| {
        let cf = facts
            .get_ts_facts(&site.file)
            .and_then(|f| f.recursion_facts.call_facts.get(&site.offset));
        super::classify::runs_unconditionally(site, owner, cf)
    };
    path.last().is_some_and(|owner| runs(owner, sink))
        && path.windows(2).all(|pair| {
            let (from, to) = (&pair[0], &pair[1]);
            from.as_file().is_some_and(|file| {
                graph.call_sites_in_file(file).iter().any(|site| {
                    site.caller_id.is_some()
                        && super::classify::known_target(site) == Some(to)
                        && super::super::source_node(site) == *from
                        && runs(from, site)
                })
            })
        })
}
