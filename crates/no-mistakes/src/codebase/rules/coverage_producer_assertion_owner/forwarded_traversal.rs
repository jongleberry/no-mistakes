use super::*;
use crate::codebase::dependencies::graph::{AssertionMember, ForwardedAssertionSite};
use std::collections::{BTreeSet, VecDeque};
#[path = "forwarded_entries.rs"]
mod entries;
pub(super) use entries::{handle_conditional_dispatch, model_contracts, Entry};
#[path = "required_frontier.rs"]
mod required_frontier;
pub(super) use required_frontier::RequiredFrontier;
#[path = "traversal_budget.rs"]
mod budget;
pub(super) use budget::Budget;
#[path = "traversal_memo.rs"]
mod memo;
pub(super) use memo::{WalkMemo, WalkTrace};

#[derive(Default)]
pub(super) struct Targets<'a> {
    ordinary: FxHashMap<NodeId, Vec<Entry<'a>>>,
    required: FxHashMap<NodeId, Vec<Entry<'a>>>,
    scoped: BTreeSet<NodeId>,
}

impl<'a> Targets<'a> {
    pub(super) fn add(&mut self, target: &NodeId, entry: Entry<'a>) {
        self.ordinary.entry(target.clone()).or_default().push(entry);
    }

    pub(super) fn add_scoped(&mut self, target: &NodeId) {
        self.scoped.insert(target.clone());
        self.add(target, Entry::default());
    }

    pub(super) fn retain_proven_targets(&mut self, site: &ResolvedCallSite) {
        self.scoped.extend(site.target_nodes().cloned());
    }

    fn require_target(&mut self, target: &NodeId, entry: Entry<'a>) {
        let entries = self.required.entry(target.clone()).or_default();
        if !entries.contains(&entry) {
            entries.push(entry);
            self.scoped.insert(target.clone());
        }
    }

    pub(super) fn require(
        &mut self,
        (cx, node): (&Context<'_, '_>, &NodeId),
        table: &'a ForwardedAssertionSite,
        members: &'a [AssertionMember],
        out: &mut Outcome,
    ) {
        if members.is_empty() {
            return;
        }
        let assertions = &cx.options.assertions;
        let mut unknown = table.site.has_unknown_target();
        for (alternative, member) in table.site.alternatives.iter().zip(members) {
            if alternative.has_unknown_target() {
                // A known fallback does not establish what this member executes.
                unknown = true;
                continue;
            }
            for candidate in alternative.targets() {
                if candidate.node.is_none_or(|node| !generator(node, cx.facts))
                    && assertions.iter().any(|selector| selector.matches_target(candidate.target))
                {
                    out.assertion = true;
                } else if let Some(target) = candidate.node {
                    self.require_target(target, Entry::member(member));
                } else {
                    let mut matched = false;
                    for contract in cx.contracts {
                        if contract.matches_member(node, candidate.target) {
                            // The configured owner does not receive the runner's arguments.
                            self.require_target(&contract.to, Entry::default());
                            matched = true;
                        }
                    }
                    unknown |= !matched;
                }
            }
        }
        if unknown {
            out.unresolved_members = true;
            out.dispatch(&table.site, "runner table member target is unknown");
        }
    }
}

pub(super) struct Visit<'a> {
    pub(super) node: NodeId,
    pub(super) depth: usize,
    pub(super) entry: Entry<'a>,
}

type VisitKey<'a> = (NodeId, entries::EntryKey<'a>);
type Seen<'a> = FxHashSet<VisitKey<'a>>;

pub(super) struct Frontier<'a> {
    seen: Seen<'a>,
    queue: VecDeque<Visit<'a>>,
}

impl<'a> Frontier<'a> {
    pub(super) fn new(visit: Visit<'a>) -> Self {
        Self {
            seen: [(visit.node.clone(), visit.entry.key())].into_iter().collect(),
            queue: VecDeque::from([visit]),
        }
    }

    pub(super) fn pop(&mut self) -> Option<Visit<'a>> {
        self.queue.pop_front()
    }

    pub(super) fn enqueue(
        &mut self,
        cx: &Context<'_, '_>,
        (node, depth, node_id): (&NodeId, usize, usize),
        targets: Targets<'a>,
        (required, budget, memo, trace): (
            &mut RequiredFrontier<'a>,
            &mut Budget<'a>,
            &WalkMemo<'a>,
            &mut WalkTrace<'a>,
        ),
        (node_out, walk_out): (&mut Outcome, &mut Outcome),
    ) {
        let max_depth = cx.options.max_depth.unwrap_or(64);
        let max_nodes = cx.options.max_nodes.unwrap_or(10000);
        let limits = (max_depth, max_nodes);
        let (mut ordinary, mut members, mut reachable) =
            (targets.ordinary, targets.required, targets.scoped);
        reachable.extend(
            cx.graph
                .dependencies_of_node(node)
                .into_iter()
                .flatten()
                .filter(|(_, kind)| matches!(kind, EdgeKind::Call | EdgeKind::AssertionOwner))
                .map(|(target, _)| target.clone()),
        );
        for target in &reachable {
            for entry in members.remove(target).into_iter().flatten() {
                trace.record_required(node_id, target.clone(), entry.clone(), node.clone());
                let visit = Visit { node: target.clone(), depth: depth + 1, entry };
                required.enqueue(visit, node, limits, budget, node_out);
            }
            for entry in ordinary.remove(target).into_iter().flatten() {
                let key = (target.clone(), entry.key());
                if self.seen.contains(&key) {
                    trace.record_seen_edge(node_id, &key);
                    continue;
                }
                let (admitted, depth_limited, node_limited) =
                    budget.admit_checked(&key, depth + 1, limits, node, node_out);
                if !admitted {
                    trace.record_cutoff(node_id, depth_limited, node_limited);
                    node_out.unresolved_members |= entry.reaches_runner_table(cx, target);
                    continue;
                }
                self.seen.insert(key.clone());
                if let Some((summary, hit_depth_limited)) =
                    memo.get(&key, depth + 1, max_depth, budget.is_full(max_nodes))
                {
                    memo::apply_summary(summary, depth + 1, limits, required, budget, walk_out);
                    trace.record_memo_hit(node_id, key, (summary.clone(), hit_depth_limited, depth + 1));
                    continue;
                }
                trace.record_edge(node_id, key);
                self.queue.push_back(Visit { node: target.clone(), depth: depth + 1, entry });
            }
        }
    }
}
