use no_mistakes_core::codebase::dependencies::graph::{
    CallEdgeExclusions, DepGraph, NodeId, ResolvedCallSite,
};
use no_mistakes_core::fx::FxHashSet;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Copy)]
pub(super) struct SinkHit<'a> {
    pub site: &'a ResolvedCallSite,
    pub kind: &'a str,
}

pub(super) struct SinkPath<'a> {
    pub hit: SinkHit<'a>,
    pub root: NodeId,
    pub nodes: Vec<NodeId>,
    pub hops: usize,
}

pub(super) struct RootTrace<'a> {
    pub reached: FxHashSet<NodeId>,
    pub paths: Vec<SinkPath<'a>>,
}

pub(super) type SinkMap<'a> = BTreeMap<NodeId, Vec<SinkHit<'a>>>;
pub(super) type SinkNodes<'a> = FxHashSet<&'a NodeId>;
pub(super) type ExcludedNodes<'a> = FxHashSet<&'a NodeId>;

pub(super) fn trace_root<'a>(
    graph: &DepGraph,
    root: &NodeId,
    sinks: &SinkMap<'a>,
    sink_nodes: &SinkNodes<'_>,
    excluded: &ExcludedNodes<'_>,
    excluded_edges: &CallEdgeExclusions,
) -> RootTrace<'a> {
    let mut paths = Vec::new();
    if excluded.contains(root) {
        return RootTrace {
            reached: FxHashSet::default(),
            paths,
        };
    }
    if let Some(hits) = sinks.get(root) {
        for hit in hits {
            paths.push(SinkPath {
                hit: *hit,
                root: root.clone(),
                hops: 0,
                nodes: vec![root.clone()],
            });
        }
    }
    let search = graph.call_sink_search_to_sinks_excluding_edges(
        root,
        sink_nodes,
        excluded,
        Some(excluded_edges),
    );
    for trace in search.traces {
        let hits = sinks
            .get(&trace.target)
            .expect("sink traces only materialize for requested sink nodes");
        for hit in hits {
            paths.push(SinkPath {
                hit: *hit,
                root: trace.root.clone(),
                hops: trace
                    .nodes
                    .windows(2)
                    .filter(|pair| pair[0].as_file() != pair[1].as_file())
                    .count(),
                nodes: trace.nodes.clone(),
            });
        }
    }
    RootTrace {
        reached: search.reached,
        paths,
    }
}

pub(super) fn ranks_before(candidate: &SinkPath<'_>, current: &SinkPath<'_>, root: &Path) -> bool {
    (
        candidate.nodes.len(),
        candidate.hops,
        candidate.root.display_name(root),
    ) < (
        current.nodes.len(),
        current.hops,
        current.root.display_name(root),
    )
}
