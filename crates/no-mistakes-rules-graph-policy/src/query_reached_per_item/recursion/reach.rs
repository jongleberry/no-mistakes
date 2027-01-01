use super::super::{EffectCheck, NodeId, ResolvedCallSite, TsFactLookup};
use super::{select_transitive_reach, Reach};
use no_mistakes_core::fx::FxHashSet;
use std::collections::BTreeMap;

/// Collect cycle nodes plus targets of calls inside cyclic owners that have
/// exclusive branches or early returns, so `sink_runs_on_pass` can tell whether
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
        if cf.exclusive_branch.is_none()
            && !has_early
            && !rf.recursive_capped_cursor_calls.contains_key(&site.offset)
        {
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

pub(super) fn select_reach_for_site(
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
