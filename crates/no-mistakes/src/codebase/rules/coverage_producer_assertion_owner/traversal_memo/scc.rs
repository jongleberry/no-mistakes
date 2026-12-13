use super::trace::{MemoHit, TraceEdge, TraceNode};
use super::*;

#[path = "tarjan.rs"]
mod tarjan;

struct SccSummary<'a> {
    summary: SubtreeSummary<'a>,
    hit_depth_limit: bool,
    strict_layered: bool,
    cacheable: bool,
}

struct CompAcc<'a> {
    k: usize,
    assertion: bool,
    unresolved_members: bool,
    has_uncertainty: bool,
    hit_depth_limit: bool,
    strict_layered: bool,
    cacheable: bool,
    max_hops: usize,
    local_req: Vec<RequiredRel<'a>>,
    req_sources: Vec<(Rc<Vec<RequiredRel<'a>>>, usize)>,
}

impl<'a> CompAcc<'a> {
    fn new(k: usize) -> Self {
        Self {
            k,
            assertion: false,
            unresolved_members: false,
            has_uncertainty: false,
            hit_depth_limit: false,
            strict_layered: k == 1,
            cacheable: true,
            max_hops: k - 1,
            local_req: Vec::new(),
            req_sources: Vec::new(),
        }
    }

    fn absorb_node(&mut self, node: &TraceNode<'a>) {
        self.assertion |= node.assertion;
        self.unresolved_members |= node.unresolved_members;
        self.has_uncertainty |= node.has_uncertainty;
        self.hit_depth_limit |= node.hit_depth_limit;
        self.cacheable &= !node.uncacheable;
        if node.hit_node_limit {
            self.max_hops = self.max_hops.max(self.k);
        }
        self.local_req.extend(node.local_required.iter().cloned());
    }

    fn absorb_summary(
        &mut self,
        summary: &SubtreeSummary<'a>,
        hit_depth_limit: bool,
        layered: bool,
        cacheable: bool,
    ) {
        self.assertion |= summary.assertion;
        self.unresolved_members |= summary.unresolved_members;
        self.has_uncertainty |= summary.has_uncertainty;
        self.hit_depth_limit |= hit_depth_limit;
        self.cacheable &= cacheable;
        self.max_hops = self.max_hops.max(self.k + summary.max_hops);
        self.strict_layered &= layered;
        if let Some((rc, off)) = &summary.required {
            self.req_sources.push((Rc::clone(rc), off + 1));
        }
    }

    fn finish(mut self) -> SccSummary<'a> {
        let has_req = !self.local_req.is_empty() || !self.req_sources.is_empty();
        let required = if self.k > 1 && has_req {
            self.cacheable = false;
            None
        } else {
            super::merge_required(self.local_req, self.req_sources)
        };
        SccSummary {
            summary: SubtreeSummary {
                assertion: self.assertion,
                unresolved_members: self.unresolved_members,
                has_uncertainty: self.has_uncertainty,
                max_hops: self.max_hops,
                required,
            },
            hit_depth_limit: self.hit_depth_limit,
            strict_layered: self.strict_layered,
            cacheable: self.cacheable,
        }
    }
}

pub(super) fn condense<'a>(
    entries: &mut FxHashMap<VisitKey<'a>, CachedEntry<'a>>,
    edges: &mut FxHashMap<VisitKey<'a>, Vec<VisitKey<'a>>>,
    trace: WalkTrace<'a>,
    budget_full: bool,
) {
    let n = trace.nodes.len();
    let mut adj = vec![Vec::new(); n];
    let mut hits = vec![Vec::new(); n];
    for (u, node) in trace.nodes.iter().enumerate() {
        let stored = edges.entry(node.key.clone()).or_default();
        for edge in &node.edges {
            let child_key = match edge {
                TraceEdge::Key(key) => {
                    adj[u].push(trace.index[key]);
                    key
                }
                TraceEdge::MemoHit(hit) => {
                    hits[u].push(hit);
                    &hit.0
                }
            };
            if !stored.contains(child_key) {
                stored.push(child_key.clone());
            }
        }
    }
    let components = tarjan::tarjan_scc(&adj);
    let mut scc_of = vec![0usize; n];
    for (id, comp) in components.iter().enumerate() {
        for &u in comp {
            scc_of[u] = id;
        }
    }
    let mut summaries: Vec<SccSummary<'a>> = Vec::with_capacity(components.len());
    for (my_scc, comp) in components.iter().enumerate() {
        let built = build_component(my_scc, comp, &trace.nodes, (&adj, &hits), (&scc_of, &summaries));
        if built.cacheable {
            record_entries(entries, comp, &trace.nodes, &built, budget_full);
        }
        summaries.push(built);
    }
}

fn build_component<'a>(
    my_scc: usize,
    comp: &[usize],
    nodes: &[TraceNode<'a>],
    (adj, hits): (&[Vec<usize>], &[Vec<&MemoHit<'a>>]),
    (scc_of, summaries): (&[usize], &[SccSummary<'a>]),
) -> SccSummary<'a> {
    let mut acc = CompAcc::new(comp.len());
    for &u in comp {
        let node = &nodes[u];
        acc.absorb_node(node);
        for &v in &adj[u] {
            let child_scc = scc_of[v];
            if child_scc == my_scc {
                acc.strict_layered &= nodes[v].depth == node.depth + 1;
            } else {
                let child = &summaries[child_scc];
                let layered = child.strict_layered && nodes[v].depth == node.depth + 1;
                acc.absorb_summary(&child.summary, child.hit_depth_limit, layered, child.cacheable);
            }
        }
        for (_, summary, depth_limited, hit_depth) in &hits[u] {
            let layered = !*depth_limited || *hit_depth == node.depth + 1;
            acc.absorb_summary(summary, *depth_limited, layered, true);
        }
    }
    acc.finish()
}

fn record_entries<'a>(
    entries: &mut FxHashMap<VisitKey<'a>, CachedEntry<'a>>,
    comp: &[usize],
    nodes: &[TraceNode<'a>],
    built: &SccSummary<'a>,
    budget_full: bool,
) {
    for &u in comp {
        let entry = entries.entry(nodes[u].key.clone()).or_default();
        if !built.hit_depth_limit {
            entry.complete = Some(built.summary.clone());
        } else if built.strict_layered {
            entry.at_depth.insert((nodes[u].depth, budget_full), built.summary.clone());
        }
    }
}
