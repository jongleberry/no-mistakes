use super::*;
use std::rc::Rc;

#[path = "traversal_memo/scc.rs"]
mod scc;
#[path = "traversal_memo/trace.rs"]
mod trace;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "traversal_memo/tests.rs"]
mod tests;
pub(in super::super) use trace::WalkTrace;

#[derive(Clone)]
pub(super) struct RequiredRel<'a> {
    pub(super) node: NodeId,
    pub(super) entry: Entry<'a>,
    pub(super) parent: NodeId,
    pub(super) hops: usize,
}

#[derive(Clone)]
pub(super) struct SubtreeSummary<'a> {
    pub(super) assertion: bool,
    pub(super) unresolved_members: bool,
    pub(super) has_uncertainty: bool,
    pub(super) max_hops: usize,
    pub(super) required: Option<(Rc<Vec<RequiredRel<'a>>>, usize)>,
}

#[derive(Default)]
struct CachedEntry<'a> {
    complete: Option<SubtreeSummary<'a>>,
    at_depth: FxHashMap<(usize, bool), SubtreeSummary<'a>>,
}

#[derive(Default)]
pub(in super::super) struct WalkMemo<'a> {
    entries: FxHashMap<VisitKey<'a>, CachedEntry<'a>>,
    edges: FxHashMap<VisitKey<'a>, Vec<VisitKey<'a>>>,
}

impl<'a> WalkMemo<'a> {
    pub(super) fn get(
        &self,
        key: &VisitKey<'a>,
        depth: usize,
        (max_depth, max_nodes): (usize, usize),
        budget: &Budget<'a>,
    ) -> Option<(&SubtreeSummary<'a>, bool)> {
        let entry = self.entries.get(key)?;
        let candidate = entry
            .complete
            .as_ref()
            .filter(|summary| depth.saturating_add(summary.max_hops) <= max_depth)
            .map(|summary| (summary, false))
            .or_else(|| {
                entry
                    .at_depth
                    .get(&(depth, budget.is_full(max_nodes)))
                    .map(|summary| (summary, true))
            })?;
        (!admits_new_budget_slot(candidate.0, depth, max_depth, budget)).then_some(candidate)
    }

    pub(in super::super) fn commit(&mut self, trace: WalkTrace<'a>, budget_full: bool) {
        scc::condense(&mut self.entries, &mut self.edges, trace, budget_full);
    }

    pub(in super::super) fn reuse_member(
        &self,
        visit: &Visit<'a>,
        options: &Options,
        required: &mut RequiredFrontier<'a>,
        budget: &mut Budget<'a>,
    ) -> Option<Outcome> {
        let max_depth = options.max_depth.unwrap_or(64);
        let max_nodes = options.max_nodes.unwrap_or(10000);
        let key = (visit.node.clone(), visit.entry.key());
        let (summary, _) = self.get(&key, visit.depth, (max_depth, max_nodes), budget)?;
        let mut proof = Outcome::default();
        apply_summary(summary, visit.depth, (max_depth, max_nodes), required, budget, &mut proof);
        Some(proof)
    }

    pub(super) fn collect_covered(
        &self,
        roots: Vec<(VisitKey<'a>, usize)>,
        max_depth: usize,
        budget: &Budget<'a>,
        covered: &mut Seen<'a>,
    ) {
        let mut best: FxHashMap<VisitKey<'a>, usize> = FxHashMap::default();
        let mut queue = VecDeque::new();
        for (key, depth) in roots {
            if best.get(&key).is_none_or(|&prev| depth < prev) {
                best.insert(key.clone(), depth);
                covered.insert(key.clone());
                queue.push_back((key, depth));
            }
        }
        while let Some((key, depth)) = queue.pop_front() {
            if depth >= max_depth || best.get(&key).copied() != Some(depth) {
                continue;
            }
            for next in self.edges.get(&key).into_iter().flatten() {
                let next_depth = depth + 1;
                if budget.contains(next) && best.get(next).is_none_or(|&prev| next_depth < prev) {
                    best.insert(next.clone(), next_depth);
                    covered.insert(next.clone());
                    queue.push_back((next.clone(), next_depth));
                }
            }
        }
    }
}

fn admits_new_budget_slot<'a>(
    summary: &SubtreeSummary<'a>,
    next_depth: usize,
    max_depth: usize,
    budget: &Budget<'a>,
) -> bool {
    let Some((items, offset)) = &summary.required else {
        return false;
    };
    items.iter().any(|item| {
        next_depth + item.hops + *offset <= max_depth
            && !budget.contains(&(item.node.clone(), item.entry.key()))
    })
}

pub(super) fn apply_summary<'a>(
    summary: &SubtreeSummary<'a>,
    next_depth: usize,
    limits: (usize, usize),
    required: &mut RequiredFrontier<'a>,
    budget: &mut Budget<'a>,
    out: &mut Outcome,
) {
    out.assertion |= summary.assertion;
    out.unresolved_members |= summary.unresolved_members;
    out.uncertain_from_memo |= summary.has_uncertainty;
    if let Some((items, offset)) = &summary.required {
        for item in items.iter() {
            required.enqueue(
                Visit {
                    node: item.node.clone(),
                    depth: next_depth + item.hops + *offset,
                    entry: item.entry.clone(),
                },
                &item.parent,
                limits,
                budget,
                out,
            );
        }
    }
}

pub(super) fn merge_required<'a>(
    local: Vec<RequiredRel<'a>>,
    mut sources: Vec<(Rc<Vec<RequiredRel<'a>>>, usize)>,
) -> Option<(Rc<Vec<RequiredRel<'a>>>, usize)> {
    if local.is_empty() && sources.is_empty() {
        return None;
    }
    if local.is_empty() && sources.len() == 1 {
        return sources.pop();
    }
    let mut best: FxHashMap<VisitKey<'a>, usize> = FxHashMap::default();
    let mut merged: Vec<RequiredRel<'a>> = Vec::new();
    let mut push = |item: RequiredRel<'a>| {
        let key = (item.node.clone(), item.entry.key());
        if let Some(&idx) = best.get(&key) {
            if item.hops < merged[idx].hops {
                merged[idx] = item;
            }
        } else {
            best.insert(key, merged.len());
            merged.push(item);
        }
    };
    local.into_iter().for_each(&mut push);
    for (items, offset) in sources {
        for item in items.iter() {
            push(RequiredRel {
                node: item.node.clone(),
                entry: item.entry.clone(),
                parent: item.parent.clone(),
                hops: item.hops + offset,
            });
        }
    }
    Some((Rc::new(merged), 0))
}
