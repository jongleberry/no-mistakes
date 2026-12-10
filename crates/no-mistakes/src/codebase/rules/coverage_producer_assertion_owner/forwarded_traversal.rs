use super::*;
use crate::codebase::dependencies::graph::ForwardedAssertionSite;
#[path = "forwarded_entries.rs"]
mod entries;
pub(super) use entries::{Entry, handle_conditional_dispatch};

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

    pub(super) fn forward_constructor(&mut self, graph: &DepGraph, class: &NodeId, entry: Entry<'a>) {
        if let Some(constructor) = graph.implicit_assertion_constructor(class) {
            self.add(constructor, entry);
        }
    }

    pub(super) fn require(
        &mut self,
        cx: &Context<'_, '_>,
        table: &'a ForwardedAssertionSite,
        members: &'a [Vec<ForwardedAssertionSite>],
        out: &mut Outcome,
    ) {
        let mut unknown = table.site.has_unknown_target();
        for (alternative, projections) in table.site.alternatives.iter().zip(members) {
            for candidate in alternative.targets() {
                if candidate.node.is_none_or(|node| !generator(node, cx.facts))
                    && cx
                        .options
                        .assertions
                        .iter()
                        .any(|selector| selector.matches_target(candidate.target))
                {
                    out.assertion = true;
                } else if let Some(target) = candidate.node {
                    let entries = self.required.entry(target.clone()).or_default();
                    if !entries.contains(&projections.as_slice()) {
                        entries.push(projections);
                        self.scoped.insert(target.clone());
                    }
                    out.assertion = true;
                } else {
                    unknown = true;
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

type Seen<'a> = FxHashSet<(NodeId, entries::EntryKey<'a>)>;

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
        (required, remaining): (&mut VecDeque<Visit<'a>>, &mut usize),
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
                if admit(node, depth, (max_depth, max_nodes), remaining, out) {
                    required.push_back(Visit {
                        node: target.clone(),
                        depth: depth + 1,
                        entry: Entry::root(projections),
                    });
                } else {
                    out.unresolved_members = true;
                }
            }
            for entry in ordinary.remove(target).into_iter().flatten() {
                let key = (target.clone(), entry.key());
                if self.seen.contains(&key) {
                    continue;
                }
                if !admit(node, depth, (max_depth, max_nodes), remaining, out) {
                    out.unresolved_members |= entry.has_required_members();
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

fn admit(
    node: &NodeId,
    depth: usize,
    (max_depth, max_nodes): (usize, usize),
    remaining: &mut usize,
    out: &mut Outcome,
) -> bool {
    if depth >= max_depth {
        out.limit("maxDepth", max_depth, node);
    }
    if *remaining == 0 {
        out.limit("maxNodes", max_nodes, node);
    }
    if depth >= max_depth || *remaining == 0 {
        return false;
    }
    *remaining -= 1;
    true
}

pub(super) fn model_contracts<'c>(
    cx: &Context<'c, '_>,
    node: &NodeId,
    site: &ResolvedCallSite,
    out: &mut Outcome,
) -> Vec<&'c ownership::Contract> {
    let modeled = cx
        .contracts
        .iter()
        .filter(|contract| contract.from == *node && contract.via.matches(site))
        .collect::<Vec<_>>();
    for contract in &modeled {
        let file = contract.to.as_file().expect("callable file");
        if unavailable(file, cx.facts) {
            out.record_source_failure(file, cx.facts);
        }
        if generator(&contract.to, cx.facts) {
            out.causes
                .insert(uncertainty::Cause::Generator(contract.to.clone()));
        }
    }
    modeled
}
