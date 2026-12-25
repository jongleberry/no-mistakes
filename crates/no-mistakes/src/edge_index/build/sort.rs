use super::super::EdgeIndex;
use std::cmp::Ordering;

pub(in crate::edge_index) fn sort_csr_by<Node, Kind>(
    index: &mut EdgeIndex<Node, Kind>,
    compare: &mut impl FnMut(&(&Node, &Kind), &(&Node, &Kind)) -> Ordering,
) {
    let nodes = &index.nodes;
    let edges = &index.edges;
    for id in 0..nodes.len() {
        let fs = index.forward_offsets.get(id).copied().unwrap_or(0) as usize;
        let fe = index.forward_offsets.get(id + 1).copied().unwrap_or(0) as usize;
        index.forward_ordinals[fs..fe].sort_by(|&a, &b| {
            let ea = &edges[a as usize];
            let eb = &edges[b as usize];
            compare(
                &(&nodes[ea.to as usize], &ea.kind),
                &(&nodes[eb.to as usize], &eb.kind),
            )
        });
        let rs = index.reverse_offsets.get(id).copied().unwrap_or(0) as usize;
        let re = index.reverse_offsets.get(id + 1).copied().unwrap_or(0) as usize;
        index.reverse_ordinals[rs..re].sort_by(|&a, &b| {
            let ea = &edges[a as usize];
            let eb = &edges[b as usize];
            compare(
                &(&nodes[ea.from as usize], &ea.kind),
                &(&nodes[eb.from as usize], &eb.kind),
            )
        });
    }
}

pub(in crate::edge_index) fn sort_csr_by_cached_key<Node, Kind, K: Ord>(
    index: &mut EdgeIndex<Node, Kind>,
    key: &mut impl FnMut(&(&Node, &Kind)) -> K,
) {
    let nodes = &index.nodes;
    let edges = &index.edges;
    for id in 0..nodes.len() {
        let fs = index.forward_offsets.get(id).copied().unwrap_or(0) as usize;
        let fe = index.forward_offsets.get(id + 1).copied().unwrap_or(0) as usize;
        index.forward_ordinals[fs..fe].sort_by_cached_key(|&ord| {
            let e = &edges[ord as usize];
            key(&(&nodes[e.to as usize], &e.kind))
        });
        let rs = index.reverse_offsets.get(id).copied().unwrap_or(0) as usize;
        let re = index.reverse_offsets.get(id + 1).copied().unwrap_or(0) as usize;
        index.reverse_ordinals[rs..re].sort_by_cached_key(|&ord| {
            let e = &edges[ord as usize];
            key(&(&nodes[e.from as usize], &e.kind))
        });
    }
}
