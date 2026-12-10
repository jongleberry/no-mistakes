use super::*;
use crate::codebase::dependencies::graph::ForwardedAssertionSite;

pub(super) type Entry<'a> = Option<(&'a ResolvedCallSite, &'a [ForwardedAssertionSite])>;

pub(super) fn at_entry<'a>(
    entry: Entry<'a>,
    site: &ResolvedCallSite,
) -> Option<&'a ForwardedAssertionSite> {
    entry?.1.iter().find(|projected| {
        projected.site.file == site.file
            && projected.site.caller_id == site.caller_id
            && projected.site.offset == site.offset
            && projected.site.source_callee == site.source_callee
    })
}

#[derive(Default)]
pub(super) struct Targets<'a> {
    ordinary: FxHashMap<NodeId, Vec<Entry<'a>>>,
    required: BTreeSet<NodeId>,
}

impl<'a> Targets<'a> {
    pub(super) fn add(&mut self, target: &NodeId, entry: Entry<'a>) {
        self.ordinary.entry(target.clone()).or_default().push(entry);
    }

    pub(super) fn require(
        &mut self,
        cx: &Context<'_, '_>,
        site: &ResolvedCallSite,
        out: &mut Outcome,
    ) {
        let mut unknown = site.has_unknown_target();
        for candidate in site.targets() {
            if candidate.node.is_none_or(|node| !generator(node, cx.facts))
                && cx
                    .options
                    .assertions
                    .iter()
                    .any(|selector| selector.matches_target(candidate.target))
            {
                out.assertion = true;
            } else if let Some(target) = candidate.node {
                self.required.insert(target.clone());
                out.assertion = true;
            } else {
                unknown = true;
            }
        }
        if unknown {
            out.unresolved_members = true;
            out.dispatch(site, "runner table member target is unknown");
        }
    }
}

pub(super) struct Visit<'a> {
    pub(super) node: NodeId,
    pub(super) depth: usize,
    pub(super) entry: Entry<'a>,
}

type Seen<'a> = FxHashSet<(NodeId, Option<(&'a Path, u32)>)>;

pub(super) struct Frontier<'a> {
    seen: Seen<'a>,
    queue: VecDeque<Visit<'a>>,
}

impl<'a> Frontier<'a> {
    pub(super) fn new(node: NodeId, depth: usize) -> Self {
        Self {
            seen: [(node.clone(), None)].into_iter().collect(),
            queue: VecDeque::from([Visit {
                node,
                depth,
                entry: None,
            }]),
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
        (required, remaining): (&mut VecDeque<(NodeId, usize)>, &mut usize),
        out: &mut Outcome,
    ) {
        let max_depth = cx.options.max_depth.unwrap_or(64);
        let max_nodes = cx.options.max_nodes.unwrap_or(10000);
        let mut ordinary = targets.ordinary;
        let mut members = targets.required;
        for (target, kind) in cx.graph.dependencies_of_node(node).into_iter().flatten() {
            if !matches!(kind, EdgeKind::Call | EdgeKind::AssertionOwner) {
                continue;
            }
            if members.remove(target) {
                if admit(node, depth, (max_depth, max_nodes), remaining, out) {
                    required.push_back((target.clone(), depth + 1));
                } else {
                    out.unresolved_members = true;
                }
            }
            for entry in ordinary.remove(target).into_iter().flatten() {
                let key = (
                    target.clone(),
                    entry.map(|(site, _)| (site.file.as_path(), site.offset)),
                );
                if self.seen.contains(&key) {
                    continue;
                }
                if !admit(node, depth, (max_depth, max_nodes), remaining, out) {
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
