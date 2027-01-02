use super::{csr_slice, EdgeIndex, EdgeNeighbors};
use std::hash::Hash;

impl<Node, Kind> EdgeIndex<Node, Kind>
where
    Node: Clone + Eq + Hash + Ord,
    Kind: Clone + Eq + Hash + Ord,
{
    #[cfg(any(test, feature = "test-instrumentation"))]
    pub(crate) fn edges_len(&self) -> usize {
        self.edges.len()
    }

    pub fn iter_edges(&self) -> impl Iterator<Item = (&Node, &Node, &Kind)> {
        self.edges.iter().map(|edge| {
            (
                &self.nodes[edge.from as usize],
                &self.nodes[edge.to as usize],
                &edge.kind,
            )
        })
    }

    pub(crate) fn contains_forward(&self, node: &Node) -> bool {
        self.node_ids
            .get(&self.nodes, node)
            .is_some_and(|id| self.has_forward[id as usize])
    }

    pub(crate) fn contains_reverse(&self, node: &Node) -> bool {
        self.node_ids
            .get(&self.nodes, node)
            .is_some_and(|id| self.has_reverse[id as usize])
    }

    pub(crate) fn has_edge(&self, from: &Node, to: &Node, kind: &Kind) -> bool {
        let Some(to_id) = self.node_ids.get(&self.nodes, to) else {
            return false;
        };
        let Some(from_id) = self.node_ids.get(&self.nodes, from) else {
            return false;
        };
        csr_slice(&self.forward_offsets, &self.forward_ordinals, from_id)
            .iter()
            .any(|&ord| {
                let edge = &self.edges[ord as usize];
                edge.to == to_id && &edge.kind == kind
            })
    }

    pub(crate) fn forward_keys(&self) -> impl Iterator<Item = &Node> {
        self.nodes
            .iter()
            .enumerate()
            .filter(|(id, _)| self.has_forward[*id])
            .map(|(_, node)| node)
    }

    pub(crate) fn reverse_keys(&self) -> impl Iterator<Item = &Node> {
        self.nodes
            .iter()
            .enumerate()
            .filter(|(id, _)| self.has_reverse[*id])
            .map(|(_, node)| node)
    }

    pub fn forward_neighbors(&self, node: &Node) -> Option<EdgeNeighbors<'_, Node, Kind>> {
        let id = self.node_ids.get(&self.nodes, node)?;
        if !self.has_forward[id as usize] {
            return None;
        }
        let ordinals = csr_slice(&self.forward_offsets, &self.forward_ordinals, id);
        Some(EdgeNeighbors::from_csr(
            &self.nodes,
            &self.edges,
            ordinals,
            true,
        ))
    }

    pub(crate) fn reverse_neighbors(&self, node: &Node) -> Option<EdgeNeighbors<'_, Node, Kind>> {
        let id = self.node_ids.get(&self.nodes, node)?;
        if !self.has_reverse[id as usize] {
            return None;
        }
        let ordinals = csr_slice(&self.reverse_offsets, &self.reverse_ordinals, id);
        Some(EdgeNeighbors::from_csr(
            &self.nodes,
            &self.edges,
            ordinals,
            false,
        ))
    }
}
