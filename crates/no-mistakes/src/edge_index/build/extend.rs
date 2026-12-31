use super::super::{csr_slice, CanonicalEdge, EdgeIndex, IndexedEdge};
use super::{intern_node, rebuild_csr};
use crate::fx::{fx_set, FxHashSet};
use std::hash::Hash;

impl<Node, Kind> EdgeIndex<Node, Kind>
where
    Node: Clone + Eq + Hash + Ord,
    Kind: Clone + Eq + Hash + Ord,
{
    /// Append edges without renumbering existing canonical ordinals.
    ///
    /// Deduplicates against existing forward ordinal slices using dense integer
    /// node IDs and rebuilds CSR offset/ordinal arrays once for the batch.
    /// The rebuild leaves every node's slice in ordinal order; callers that need
    /// sorted adjacency must sort again afterwards.
    pub(crate) fn extend_edges_preserving_ordinals(
        &mut self,
        edges: impl IntoIterator<Item = CanonicalEdge<Node, Kind>>,
    ) {
        let base_node_count = self.nodes.len();
        let mut seen_new: FxHashSet<(u32, u32, Kind)> = fx_set();
        let mut added = false;

        for edge in edges {
            let from = intern_node(
                &mut self.nodes,
                &mut self.node_ids,
                &mut self.has_forward,
                &mut self.has_reverse,
                edge.from,
            );
            let to = intern_node(
                &mut self.nodes,
                &mut self.node_ids,
                &mut self.has_forward,
                &mut self.has_reverse,
                edge.to,
            );
            let exists_in_base = (from as usize) < base_node_count
                && (to as usize) < base_node_count
                && csr_slice(&self.forward_offsets, &self.forward_ordinals, from)
                    .iter()
                    .any(|&ord| {
                        let existing = &self.edges[ord as usize];
                        existing.to == to && existing.kind == edge.kind
                    });
            if exists_in_base || !seen_new.insert((from, to, edge.kind.clone())) {
                continue;
            }
            self.has_forward[from as usize] = true;
            self.has_reverse[to as usize] = true;
            self.edges.push(IndexedEdge {
                from,
                to,
                kind: edge.kind,
            });
            added = true;
        }
        if added || self.nodes.len() != base_node_count {
            let (fo, fv, ro, rv) = rebuild_csr(self.nodes.len(), &self.edges);
            self.forward_offsets = fo;
            self.forward_ordinals = fv;
            self.reverse_offsets = ro;
            self.reverse_ordinals = rv;
            super::shrink_storage(self);
        }
    }
}
