use super::trace::{MemoHit, TraceEdge, TraceNode};
use super::{SubtreeSummary, FxHashMap, VisitKey, WalkTrace};

#[path = "tarjan.rs"]
mod tarjan;

struct SccSummary {
    summary: SubtreeSummary,
    hit_depth_limit: bool,
    cacheable: bool,
}

struct CompAcc {
    k: usize,
    assertion: bool,
    unresolved_members: bool,
    has_uncertainty: bool,
    hit_depth_limit: bool,
    cacheable: bool,
    max_hops: usize,
}

impl CompAcc {
    fn new(k: usize) -> Self {
        Self {
            k,
            assertion: false,
            unresolved_members: false,
            has_uncertainty: false,
            hit_depth_limit: false,
            cacheable: true,
            max_hops: k - 1,
        }
    }

    fn absorb_node(&mut self, node: &TraceNode<'_>) {
        self.assertion |= node.assertion;
        self.unresolved_members |= node.unresolved_members;
        self.has_uncertainty |= node.has_uncertainty;
        self.hit_depth_limit |= node.hit_depth_limit;
        // Never cache subtrees that dispatch nested runner tables.
        self.cacheable &= !node.uncacheable && !node.has_required;
        if node.hit_node_limit {
            self.max_hops = self.max_hops.max(self.k);
        }
    }

    fn absorb_summary(&mut self, summary: SubtreeSummary, hit_depth_limit: bool, cacheable: bool) {
        self.assertion |= summary.assertion;
        self.unresolved_members |= summary.unresolved_members;
        self.has_uncertainty |= summary.has_uncertainty;
        self.hit_depth_limit |= hit_depth_limit;
        self.cacheable &= cacheable;
        self.max_hops = self.max_hops.max(self.k + summary.max_hops);
    }

    fn finish(self) -> SccSummary {
        SccSummary {
            summary: SubtreeSummary {
                assertion: self.assertion,
                unresolved_members: self.unresolved_members,
                has_uncertainty: self.has_uncertainty,
                max_hops: self.max_hops,
            },
            hit_depth_limit: self.hit_depth_limit,
            cacheable: self.cacheable,
        }
    }
}

pub(super) fn condense<'a>(
    entries: &mut FxHashMap<VisitKey<'a>, SubtreeSummary>,
    edges: &mut FxHashMap<VisitKey<'a>, Vec<VisitKey<'a>>>,
    trace: WalkTrace<'a>,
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
    let mut summaries: Vec<SccSummary> = Vec::with_capacity(components.len());
    for (my_scc, comp) in components.iter().enumerate() {
        let built = build_component(my_scc, comp, &trace.nodes, (&adj, &hits), (&scc_of, &summaries));
        if built.cacheable && !built.hit_depth_limit {
            for &u in comp {
                entries.insert(trace.nodes[u].key.clone(), built.summary);
            }
        }
        summaries.push(built);
    }
}

fn build_component<'a>(
    my_scc: usize,
    comp: &[usize],
    nodes: &[TraceNode<'a>],
    (adj, hits): (&[Vec<usize>], &[Vec<&MemoHit<'a>>]),
    (scc_of, summaries): (&[usize], &[SccSummary]),
) -> SccSummary {
    let mut acc = CompAcc::new(comp.len());
    for &u in comp {
        acc.absorb_node(&nodes[u]);
        for &v in &adj[u] {
            let child_scc = scc_of[v];
            if child_scc != my_scc {
                let child = &summaries[child_scc];
                acc.absorb_summary(child.summary, child.hit_depth_limit, child.cacheable);
            }
        }
        for (_, summary) in &hits[u] {
            acc.absorb_summary(*summary, false, true);
        }
    }
    acc.finish()
}
