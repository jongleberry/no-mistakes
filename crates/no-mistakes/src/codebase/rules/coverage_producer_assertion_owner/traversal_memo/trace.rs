use super::*;

pub(super) type MemoHit<'a> = (VisitKey<'a>, SubtreeSummary<'a>, bool, usize);

pub(super) enum TraceEdge<'a> {
    Key(VisitKey<'a>),
    MemoHit(MemoHit<'a>),
}

pub(super) struct TraceNode<'a> {
    pub(super) key: VisitKey<'a>,
    pub(super) depth: usize,
    pub(super) assertion: bool,
    pub(super) unresolved_members: bool,
    pub(super) has_uncertainty: bool,
    pub(super) hit_depth_limit: bool,
    pub(super) hit_node_limit: bool,
    pub(super) uncacheable: bool,
    pub(super) local_required: Vec<RequiredRel<'a>>,
    pub(super) edges: Vec<TraceEdge<'a>>,
}

#[derive(Default)]
pub(in super::super::super) struct WalkTrace<'a> {
    pub(super) nodes: Vec<TraceNode<'a>>,
    pub(super) index: FxHashMap<VisitKey<'a>, usize>,
    memo_hits: FxHashMap<VisitKey<'a>, MemoHit<'a>>,
}

impl<'a> WalkTrace<'a> {
    pub(in super::super::super) fn begin_node(&mut self, key: VisitKey<'a>, depth: usize) -> usize {
        let id = self.nodes.len();
        self.index.insert(key.clone(), id);
        self.nodes.push(TraceNode {
            key,
            depth,
            assertion: false,
            unresolved_members: false,
            has_uncertainty: false,
            hit_depth_limit: false,
            hit_node_limit: false,
            uncacheable: false,
            local_required: Vec::new(),
            edges: Vec::new(),
        });
        id
    }

    pub(in super::super::super) fn finish_node(&mut self, id: usize, out: &Outcome) {
        let node = &mut self.nodes[id];
        node.assertion |= out.assertion;
        node.unresolved_members |= out.unresolved_members;
        node.has_uncertainty |=
            out.uncertain_from_memo || !out.causes.is_empty() || !out.source_failures.is_empty();
    }

    pub(in super::super) fn record_required(
        &mut self,
        id: usize,
        node: NodeId,
        entry: Entry<'a>,
        parent: NodeId,
    ) {
        self.nodes[id].local_required.push(RequiredRel {
            node,
            entry,
            parent,
            hops: 1,
        });
    }

    pub(in super::super) fn record_edge(&mut self, id: usize, key: VisitKey<'a>) {
        self.nodes[id].edges.push(TraceEdge::Key(key));
    }

    pub(in super::super) fn record_seen_edge(&mut self, id: usize, key: &VisitKey<'a>) {
        let edge = match self.memo_hits.get(key) {
            Some(hit) => TraceEdge::MemoHit(hit.clone()),
            None => TraceEdge::Key(key.clone()),
        };
        self.nodes[id].edges.push(edge);
    }

    pub(in super::super) fn record_covered_edge(
        &mut self,
        id: usize,
        key: &VisitKey<'a>,
        depth: usize,
        limits: (usize, usize),
        budget: &Budget<'a>,
        memo: &WalkMemo<'a>,
    ) {
        if let Some((summary, depth_limited)) = memo.get(key, depth, limits, budget) {
            self.nodes[id].edges.push(TraceEdge::MemoHit((
                key.clone(),
                summary.clone(),
                depth_limited,
                depth,
            )));
        } else {
            self.nodes[id].uncacheable = true;
        }
    }

    pub(in super::super) fn record_memo_hit(&mut self, id: usize, key: VisitKey<'a>, hit: MemoHit<'a>) {
        self.memo_hits.insert(key, hit.clone());
        self.nodes[id].edges.push(TraceEdge::MemoHit(hit));
    }

    pub(in super::super) fn record_cutoff(
        &mut self,
        id: usize,
        depth_limited: bool,
        node_limited: bool,
    ) {
        self.nodes[id].hit_depth_limit |= depth_limited;
        self.nodes[id].hit_node_limit |= node_limited;
    }
}
