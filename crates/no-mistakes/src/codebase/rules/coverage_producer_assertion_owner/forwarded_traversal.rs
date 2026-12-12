use super::*;
use crate::codebase::dependencies::graph::ForwardedAssertionSite;
use std::collections::{BTreeSet, VecDeque};
#[path = "forwarded_entries.rs"]
mod entries;
pub(super) use entries::{handle_conditional_dispatch, model_contracts, Entry};
#[path = "required_frontier.rs"]
mod required_frontier;
pub(super) use required_frontier::RequiredFrontier;

#[derive(Default)]
pub(super) struct Targets<'a> {
    ordinary: FxHashMap<NodeId, Vec<Entry<'a>>>,
    required: FxHashMap<NodeId, Vec<&'a [ForwardedAssertionSite]>>,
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

    fn require_target(&mut self, target: &NodeId, projections: &'a [ForwardedAssertionSite]) {
        let entries = self.required.entry(target.clone()).or_default();
        if !entries.contains(&projections) {
            entries.push(projections);
            self.scoped.insert(target.clone());
        }
    }

    pub(super) fn require(
        &mut self,
        (cx, node): (&Context<'_, '_>, &NodeId),
        table: &'a ForwardedAssertionSite,
        members: &'a [Vec<ForwardedAssertionSite>],
        out: &mut Outcome,
    ) {
        if members.is_empty() {
            return;
        }
        let assertions = &cx.options.assertions;
        let mut unknown = table.site.has_unknown_target();
        for (alternative, projections) in table.site.alternatives.iter().zip(members) {
            if alternative.has_unknown_target() {
                // A known fallback does not establish what this member executes.
                unknown = true;
                continue;
            }
            for candidate in alternative.targets() {
                if candidate.node.is_none_or(|node| !generator(node, cx.facts))
                    && assertions
                        .iter()
                        .any(|selector| selector.matches_target(candidate.target))
                {
                    out.assertion = true;
                } else if let Some(target) = candidate.node {
                    self.require_target(target, projections);
                } else {
                    let mut matched = false;
                    for contract in cx.contracts {
                        if contract.from == *node && contract.via.matches_target(candidate.target) {
                            // The configured owner does not receive the runner's arguments.
                            self.require_target(&contract.to, &[]);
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
            seen: [(visit.node.clone(), visit.entry.key())]
                .into_iter()
                .collect(),
            queue: VecDeque::from([visit]),
        }
    }

    pub(super) fn pop(&mut self) -> Option<Visit<'a>> {
        self.queue.pop_front()
    }

    pub(super) fn enqueue(
        &mut self,
        cx: &Context<'_, '_>,
        (node, depth): (&NodeId, usize),
        targets: Targets<'a>,
        (required, budget): (&mut RequiredFrontier<'a>, &mut Budget<'a>),
        out: &mut Outcome,
    ) {
        let max_depth = cx.options.max_depth.unwrap_or(64);
        let max_nodes = cx.options.max_nodes.unwrap_or(10000);
        let mut ordinary = targets.ordinary;
        let mut members = targets.required;
        let mut reachable = targets.scoped;
        reachable.extend(
            cx.graph
                .dependencies_of_node(node)
                .into_iter()
                .flatten()
                .filter(|(_, kind)| matches!(kind, EdgeKind::Call | EdgeKind::AssertionOwner))
                .map(|(target, _)| target.clone()),
        );
        for target in &reachable {
            for projections in members.remove(target).into_iter().flatten() {
                required.enqueue(
                    Visit {
                        node: target.clone(),
                        depth: depth + 1,
                        entry: Entry::root(projections),
                    },
                    node,
                    (max_depth, max_nodes),
                    budget,
                    out,
                );
            }
            for entry in ordinary.remove(target).into_iter().flatten() {
                let key = (target.clone(), entry.key());
                if self.seen.contains(&key) {
                    continue;
                }
                if !budget.admit(&key, depth + 1, (max_depth, max_nodes), node, out) {
                    out.unresolved_members |= cx.table_paths.contains(target)
                        || entry.reaches_runner_table(cx.table_paths, target, cx.contracts);
                    continue;
                }
                self.seen.insert(key);
                self.queue.push_back(Visit {
                    node: target.clone(),
                    depth: depth + 1,
                    entry,
                });
            }
        }
    }
}

pub(super) struct Budget<'a>(Seen<'a>);

impl<'a> Budget<'a> {
    pub(super) fn new(root: &Visit<'a>) -> Self {
        Self([(root.node.clone(), root.entry.key())].into_iter().collect())
    }

    fn admit(
        &mut self,
        key: &VisitKey<'a>,
        depth: usize,
        (max_depth, max_nodes): (usize, usize),
        parent: &NodeId,
        out: &mut Outcome,
    ) -> bool {
        let exhausted = self.0.len() >= max_nodes && !self.0.contains(key);
        if depth > max_depth {
            out.limit("maxDepth", max_depth, parent);
        }
        if exhausted {
            out.limit("maxNodes", max_nodes, parent);
        }
        if depth > max_depth || exhausted {
            return false;
        }
        self.0.insert(key.clone());
        true
    }
}
