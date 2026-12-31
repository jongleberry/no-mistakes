use super::build::{intern_node, rebuild_csr};
use super::{csr_slice, CanonicalEdge, EdgeIndex, IndexedEdge};
use crate::fx::FxHashMap;
use std::cmp::Ordering;
use std::collections::HashSet;
use std::hash::Hash;

impl super::node_table::NodeIdTable {
    pub(crate) fn len(&self) -> usize {
        self.len
    }

    pub(crate) fn slots_len(&self) -> usize {
        self.slots.len()
    }
}

impl<Node, Kind> EdgeIndex<Node, Kind>
where
    Node: Clone + Eq + Hash + Ord,
    Kind: Clone + Eq + Hash + Ord,
{
    /// Test-only legacy constructor used by the global-sort oracle.
    pub(crate) fn from_adjacency_maps_by(
        forward: FxHashMap<Node, Vec<(Node, Kind)>>,
        reverse: FxHashMap<Node, Vec<(Node, Kind)>>,
        mut compare: impl FnMut(&CanonicalEdge<Node, Kind>, &CanonicalEdge<Node, Kind>) -> Ordering,
    ) -> Self {
        assert_adjacency_maps_are_consistent(&forward, &reverse);

        let mut raw_edges = Vec::with_capacity(forward.values().map(Vec::len).sum());
        for (from, adjacent) in &forward {
            for (to, kind) in adjacent {
                raw_edges.push(CanonicalEdge::new(from.clone(), to.clone(), kind.clone()));
            }
        }
        raw_edges.sort_by(&mut compare);
        raw_edges.dedup();

        let mut index = Self::default();
        for node in forward.keys() {
            let id = intern_node(
                &mut index.nodes,
                &mut index.node_ids,
                &mut index.has_forward,
                &mut index.has_reverse,
                node.clone(),
            );
            index.has_forward[id as usize] = true;
        }
        for node in reverse.keys() {
            let id = intern_node(
                &mut index.nodes,
                &mut index.node_ids,
                &mut index.has_forward,
                &mut index.has_reverse,
                node.clone(),
            );
            index.has_reverse[id as usize] = true;
        }
        for edge in raw_edges {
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
        index
    }

    pub(crate) fn edges_vec(&self) -> Vec<CanonicalEdge<Node, Kind>> {
        self.iter_edges()
            .map(|(from, to, kind)| CanonicalEdge::new(from.clone(), to.clone(), kind.clone()))
            .collect()
    }

    pub(crate) fn forward_ordinals_of(&self, node: &Node) -> Option<&[u32]> {
        let id = self.node_ids.get(&self.nodes, node)?;
        self.has_forward[id as usize]
            .then(|| csr_slice(&self.forward_offsets, &self.forward_ordinals, id))
    }

    pub(crate) fn reverse_ordinals_of(&self, node: &Node) -> Option<&[u32]> {
        let id = self.node_ids.get(&self.nodes, node)?;
        self.has_reverse[id as usize]
            .then(|| csr_slice(&self.reverse_offsets, &self.reverse_ordinals, id))
    }
}

pub(super) fn assert_adjacency_maps_are_consistent<Node, Kind>(
    forward: &FxHashMap<Node, Vec<(Node, Kind)>>,
    reverse: &FxHashMap<Node, Vec<(Node, Kind)>>,
) where
    Node: Clone + Eq + Hash,
    Kind: Clone + Eq + Hash,
{
    let forward_edges = forward
        .iter()
        .flat_map(|(from, adjacent)| {
            adjacent
                .iter()
                .map(|(to, kind)| (from.clone(), to.clone(), kind.clone()))
        })
        .collect::<HashSet<_>>();
    let reverse_edges = reverse
        .iter()
        .flat_map(|(to, adjacent)| {
            adjacent
                .iter()
                .map(|(from, kind)| (from.clone(), to.clone(), kind.clone()))
        })
        .collect::<HashSet<_>>();
    assert!(
        forward_edges == reverse_edges,
        "forward and reverse adjacency maps must describe identical edges"
    );
}
