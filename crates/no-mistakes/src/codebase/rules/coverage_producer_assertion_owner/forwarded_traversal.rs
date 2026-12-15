use super::{ResolvedCallSite, Context, Outcome, builtins, NodeId, ownership, unavailable, generator, uncertainty, DepGraph, Path, FxHashMap, Options, FxHashSet, EdgeKind};
use std::collections::VecDeque;
#[path = "forwarded_dispatch.rs"]
mod dispatch;
pub(super) use dispatch::{handle_conditional_dispatch, merge_supplied_target, model_contracts};
#[path = "forwarded_entries.rs"]
mod entries;
pub(super) use entries::{Entry, Projection};
#[path = "required_frontier.rs"]
mod required_frontier;
use required_frontier::ObligationKind;
pub(super) use required_frontier::RequiredFrontier;
#[path = "traversal_budget.rs"]
mod budget;
pub(super) use budget::Budget;
#[path = "traversal_memo.rs"]
mod memo;
pub(super) use memo::{WalkMemo, WalkTrace};
#[path = "traversal_targets.rs"]
mod targets;
pub(super) use targets::Targets;

pub(super) struct Visit<'a> {
    pub(super) node: NodeId,
    pub(super) depth: usize,
    pub(super) entry: Entry<'a>,
}

type VisitKey<'a> = (NodeId, entries::EntryKey<'a>);
type Seen<'a> = FxHashSet<VisitKey<'a>>;

pub(super) struct Frontier<'a> {
    seen: Seen<'a>,
    covered_by_memo: FxHashMap<VisitKey<'a>, usize>,
    pending_covered: Vec<(VisitKey<'a>, usize)>,
    queue: VecDeque<Visit<'a>>,
}

impl<'a> Frontier<'a> {
    pub(super) fn new(visit: Visit<'a>) -> Self {
        Self {
            seen: [(visit.node.clone(), visit.entry.key())].into_iter().collect(),
            covered_by_memo: FxHashMap::default(),
            pending_covered: Vec::new(),
            queue: VecDeque::from([visit]),
        }
    }

    pub(super) fn pop(&mut self) -> Option<Visit<'a>> {
        self.queue.pop_front()
    }

    fn is_covered(&self, target: &VisitKey<'a>, next_depth: usize) -> bool {
        self.covered_by_memo
            .get(target)
            .is_some_and(|&covered_depth| covered_depth <= next_depth)
    }

    fn materialize_and_check(
        &mut self,
        target: &VisitKey<'a>,
        next_depth: usize,
        max_depth: usize,
        budget: &Budget<'a>,
        memo: &WalkMemo<'a>,
    ) -> bool {
        if !self.pending_covered.is_empty() {
            let pending = std::mem::take(&mut self.pending_covered);
            memo.collect_covered(pending, max_depth, budget, &mut self.covered_by_memo);
        }
        self.is_covered(target, next_depth)
    }

    pub(super) fn enqueue(
        &mut self,
        cx: &Context<'_, '_>,
        (node, depth, node_id): (&NodeId, usize, usize),
        targets: Targets<'a>,
        (required, budget, memo, mut trace): (
            &mut RequiredFrontier<'a>,
            &mut Budget<'a>,
            &WalkMemo<'a>,
            Option<&mut WalkTrace<'a>>,
        ),
        (node_out, walk_out): (&mut Outcome, &mut Outcome),
    ) {
        let limits = (cx.options.max_depth.unwrap_or(64), cx.options.max_nodes.unwrap_or(10000));
        let (mut ordinary, mut members, groups, mut reachable) = (
            targets.ordinary,
            targets.required,
            targets.required_groups,
            targets.scoped,
        );
        reachable.extend(
            cx.graph
                .dependencies_of_node(node)
                .into_iter()
                .flatten()
                .filter(|(_, kind)| matches!(kind, EdgeKind::Call | EdgeKind::AssertionOwner))
                .map(|(target, _)| target.clone()),
        );
        let mut group_proofs = FxHashMap::default();
        for target in &reachable {
            for entry in members.remove(target).into_iter().flatten() {
                if let Some(trace) = trace.as_deref_mut() {
                    trace.record_required(node_id);
                }
                let visit = Visit { node: target.clone(), depth: depth + 1, entry };
                required.enqueue(visit, node, limits, budget, node_out);
            }
            if groups.iter().any(|(_, group)| group.contains(target)) {
                if let Some(trace) = trace.as_deref_mut() {
                    trace.record_required(node_id);
                }
                let visit = Visit { node: target.clone(), depth: depth + 1, entry: Entry::default() };
                group_proofs.insert(target.clone(), required.schedule(visit, node, limits, budget, node_out));
            }
            for entry in ordinary.remove(target).into_iter().flatten() {
                self.enqueue_ordinary(
                    cx,
                    (node, target, depth, node_id),
                    entry,
                    limits,
                    (budget, memo, trace.as_deref_mut()),
                    (node_out, walk_out),
                );
            }
        }
        for (kind, group) in groups {
            required.require_group(kind, group.iter().map(|target| group_proofs[target]).collect());
        }
    }

    fn enqueue_ordinary(
        &mut self,
        cx: &Context<'_, '_>,
        (node, target, depth, node_id): (&NodeId, &NodeId, usize, usize),
        entry: Entry<'a>,
        limits: (usize, usize),
        (budget, memo, trace): (&mut Budget<'a>, &WalkMemo<'a>, Option<&mut WalkTrace<'a>>),
        (node_out, walk_out): (&mut Outcome, &mut Outcome),
    ) {
        let (max_depth, _) = limits;
        let next_depth = depth + 1;
        let key = (target.clone(), entry.key());
        if self.seen.contains(&key) {
            if let Some(trace) = trace {
                trace.record_seen_edge(node_id, &key);
            }
            return;
        }
        let has_memo = !memo.is_empty();
        let in_budget = has_memo && budget.contains(&key);
        if self.is_covered(&key, next_depth)
            || (next_depth > max_depth
                && in_budget
                && self.materialize_and_check(&key, next_depth, max_depth, budget, memo))
        {
            if let Some(trace) = trace {
                trace.record_covered_edge(node_id, &key, next_depth, max_depth, memo);
            }
            return;
        }
        let (admitted, depth_limited, node_limited) =
            budget.admit_checked(&key, next_depth, limits, node, node_out);
        if !admitted {
            if let Some(trace) = trace {
                trace.record_cutoff(node_id, depth_limited, node_limited);
            }
            node_out.unresolved_members |= entry.reaches_runner_table(cx, target);
            return;
        }
        if has_memo {
            if let Some(summary) = memo.get(&key, next_depth, max_depth) {
                self.seen.insert(key.clone());
                self.pending_covered.push((key.clone(), next_depth));
                memo::apply_summary(summary, walk_out);
                if let Some(trace) = trace {
                    trace.record_memo_hit(node_id, key.clone(), (key, summary));
                }
                return;
            }
            if in_budget && self.materialize_and_check(&key, next_depth, max_depth, budget, memo) {
                if let Some(trace) = trace {
                    trace.record_covered_edge(node_id, &key, next_depth, max_depth, memo);
                }
                return;
            }
        }
        self.seen.insert(key.clone());
        if let Some(trace) = trace {
            trace.record_edge(node_id, key);
        }
        self.queue.push_back(Visit { node: target.clone(), depth: next_depth, entry });
    }
}
