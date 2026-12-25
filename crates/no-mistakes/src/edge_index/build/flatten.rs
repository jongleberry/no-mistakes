use super::super::{EdgeIndex, IndexedEdge};
use super::{intern_node, prefix_sums};
use crate::fx::FxHashMap;
use rayon::prelude::*;
use std::cmp::Ordering;
use std::hash::Hash;

impl<Node, Kind> EdgeIndex<Node, Kind>
where
    Node: Clone + Eq + Hash + Ord + Sync,
    Kind: Clone + Eq + Hash + Ord + Sync,
{
    /// Build directly from a normalized (sorted + deduplicated) forward map
    /// without ever constructing a build-time reverse map.
    ///
    /// Source nodes are sorted once by `source_key`, edges and forward CSR
    /// ordinals are emitted in one linear pass, reverse CSR ordinals are
    /// scattered from in-degrees, and each reverse slice is sorted in parallel.
    pub(crate) fn from_normalized_forward_map_by_cached_source_key<K: Ord>(
        mut forward: FxHashMap<Node, Vec<(Node, Kind)>>,
        mut source_key: impl FnMut(&Node) -> K,
        sort_reverse: impl Fn(&[Node], &[IndexedEdge<Kind>], &mut [u32]) + Sync,
    ) -> Self {
        let mut sources: Vec<(K, Node)> =
            crate::perf_trace::trace("graph.canonical_flatten", || {
                let mut list: Vec<(K, Node)> = forward
                    .keys()
                    .map(|node| (source_key(node), node.clone()))
                    .collect();
                list.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));
                list
            });

        let mut nodes = Vec::with_capacity(forward.len());
        let mut node_ids = crate::fx::fx_map_with_capacity(forward.len());
        let mut has_forward = Vec::with_capacity(forward.len());
        let mut has_reverse = Vec::with_capacity(forward.len());
        let edge_capacity: usize = forward.values().map(Vec::len).sum();
        let mut edges = Vec::with_capacity(edge_capacity);

        crate::perf_trace::trace("graph.ordinal_construction", || {
            for (_, from) in sources.drain(..) {
                let adjacent = forward.remove(&from).unwrap_or_default();
                let from_id = intern_node(
                    &mut nodes,
                    &mut node_ids,
                    &mut has_forward,
                    &mut has_reverse,
                    from,
                );
                has_forward[from_id as usize] = true;
                for (to, kind) in adjacent {
                    let to_id = intern_node(
                        &mut nodes,
                        &mut node_ids,
                        &mut has_forward,
                        &mut has_reverse,
                        to,
                    );
                    has_reverse[to_id as usize] = true;
                    edges.push(IndexedEdge {
                        from: from_id,
                        to: to_id,
                        kind,
                    });
                }
            }
        });
        drop(forward);

        let node_count = nodes.len();
        let mut fwd_counts = vec![0_u32; node_count];
        let mut rev_counts = vec![0_u32; node_count];
        for edge in &edges {
            fwd_counts[edge.from as usize] += 1;
            rev_counts[edge.to as usize] += 1;
        }
        let forward_offsets = prefix_sums(&fwd_counts);
        let reverse_offsets = prefix_sums(&rev_counts);
        let mut fwd_cursor = forward_offsets[..node_count].to_vec();
        let mut rev_cursor = reverse_offsets[..node_count].to_vec();
        let mut forward_ordinals = vec![0_u32; edges.len()];
        let mut reverse_ordinals = vec![0_u32; edges.len()];
        for (ord, edge) in edges.iter().enumerate() {
            let ord = ord as u32;
            let f = edge.from as usize;
            forward_ordinals[fwd_cursor[f] as usize] = ord;
            fwd_cursor[f] += 1;
            let r = edge.to as usize;
            reverse_ordinals[rev_cursor[r] as usize] = ord;
            rev_cursor[r] += 1;
        }

        crate::perf_trace::trace("graph.reverse_adjacency_normalization", || {
            let mut slices = Vec::with_capacity(node_count);
            let mut rest = reverse_ordinals.as_mut_slice();
            for window in reverse_offsets.windows(2) {
                let len = (window[1] - window[0]) as usize;
                let (head, tail) = rest.split_at_mut(len);
                if len > 1 {
                    slices.push(head);
                }
                rest = tail;
            }
            slices
                .into_par_iter()
                .for_each(|slice| sort_reverse(&nodes, &edges, slice));
        });

        Self {
            nodes,
            node_ids,
            has_forward,
            has_reverse,
            edges,
            forward_offsets,
            forward_ordinals,
            reverse_offsets,
            reverse_ordinals,
        }
    }

    #[cfg_attr(
        not(any(test, feature = "test-instrumentation")),
        expect(
            dead_code,
            reason = "Tests compare comparator and cached-key flattening."
        )
    )]
    pub(crate) fn from_normalized_adjacency_maps_by_source(
        forward: FxHashMap<Node, Vec<(Node, Kind)>>,
        reverse: FxHashMap<Node, Vec<(Node, Kind)>>,
        mut compare_sources: impl FnMut(&Node, &Node) -> Ordering,
    ) -> Self {
        #[cfg(debug_assertions)]
        super::assert_adjacency_maps_are_consistent(&forward, &reverse);
        let _ = reverse;
        let mut sources = forward.keys().cloned().collect::<Vec<_>>();
        sources.sort_by(|left, right| compare_sources(left, right));
        let rank: FxHashMap<Node, usize> = sources
            .into_iter()
            .enumerate()
            .map(|(i, n)| (n, i))
            .collect();
        Self::from_normalized_forward_map_by_cached_source_key(
            forward,
            |node| rank[node],
            |nodes, edges, slice| {
                slice.sort_by(|&a, &b| {
                    let ea = &edges[a as usize];
                    let eb = &edges[b as usize];
                    nodes[ea.from as usize]
                        .cmp(&nodes[eb.from as usize])
                        .then_with(|| ea.kind.cmp(&eb.kind))
                });
            },
        )
    }

    #[cfg(test)]
    pub(crate) fn from_normalized_adjacency_maps_by_cached_source_key<K: Ord>(
        forward: FxHashMap<Node, Vec<(Node, Kind)>>,
        reverse: FxHashMap<Node, Vec<(Node, Kind)>>,
        source_key: impl FnMut(&Node) -> K,
    ) -> Self {
        #[cfg(debug_assertions)]
        super::assert_adjacency_maps_are_consistent(&forward, &reverse);
        let _ = reverse;
        Self::from_normalized_forward_map_by_cached_source_key(
            forward,
            source_key,
            |nodes, edges, slice| {
                slice.sort_by(|&a, &b| {
                    let ea = &edges[a as usize];
                    let eb = &edges[b as usize];
                    nodes[ea.from as usize]
                        .cmp(&nodes[eb.from as usize])
                        .then_with(|| ea.kind.cmp(&eb.kind))
                });
            },
        )
    }
}
