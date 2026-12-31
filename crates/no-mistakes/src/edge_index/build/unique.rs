use super::super::{CanonicalEdge, EdgeIndex, IndexedEdge};
use super::{intern_node, rebuild_csr};
#[cfg(debug_assertions)]
use std::collections::HashSet;
use std::hash::Hash;

impl<Node, Kind> EdgeIndex<Node, Kind>
where
    Node: Clone + Eq + Hash + Ord,
    Kind: Clone + Eq + Hash + Ord,
{
    /// Build from canonical edges that are already unique, retaining their
    /// supplied ordinal order without a second deduplication pass.
    pub(crate) fn from_unique_edges_in_order(edges: Vec<CanonicalEdge<Node, Kind>>) -> Self {
        #[cfg(debug_assertions)]
        assert_edges_are_unique(&edges);

        let mut index = Self::default();
        index.edges.reserve(edges.len());
        for edge in edges {
            let from = intern_node(
                &mut index.nodes,
                &mut index.node_ids,
                &mut index.has_forward,
                &mut index.has_reverse,
                edge.from,
            );
            let to = intern_node(
                &mut index.nodes,
                &mut index.node_ids,
                &mut index.has_forward,
                &mut index.has_reverse,
                edge.to,
            );
            index.has_forward[from as usize] = true;
            index.has_reverse[to as usize] = true;
            index.edges.push(IndexedEdge {
                from,
                to,
                kind: edge.kind,
            });
        }
        let (fo, fv, ro, rv) = rebuild_csr(index.nodes.len(), &index.edges);
        index.forward_offsets = fo;
        index.forward_ordinals = fv;
        index.reverse_offsets = ro;
        index.reverse_ordinals = rv;
        index.sort_adjacency_by(|left, right| left.cmp(right));
        super::shrink_storage(&mut index);
        index
    }
}

#[cfg(debug_assertions)]
fn assert_edges_are_unique<Node, Kind>(edges: &[CanonicalEdge<Node, Kind>])
where
    Node: Eq + Hash,
    Kind: Eq + Hash,
{
    let mut seen = HashSet::with_capacity(edges.len());
    assert!(
        edges.iter().all(|edge| seen.insert(edge)),
        "already-unique edge input must not contain duplicates"
    );
}
