#[cfg(test)]
use super::csr_slice;
use super::{CanonicalEdge, EdgeIndex, IndexedEdge};
#[cfg(debug_assertions)]
use crate::fx::FxHashMap;
use crate::fx::{fx_set, FxHashSet};
#[cfg(debug_assertions)]
use std::collections::HashSet;
use std::hash::Hash;

mod extend;
mod flatten;
mod sort;
mod unique;

pub(in crate::edge_index) use sort::{sort_csr_by, sort_csr_by_cached_key};

pub(super) fn intern_node<Node: Clone + Eq + Hash>(
    nodes: &mut Vec<Node>,
    node_ids: &mut crate::fx::FxHashMap<Node, u32>,
    has_forward: &mut Vec<bool>,
    has_reverse: &mut Vec<bool>,
    node: Node,
) -> u32 {
    if let Some(&id) = node_ids.get(&node) {
        return id;
    }
    let id = u32::try_from(nodes.len()).expect("edge index node count exceeds u32::MAX");
    node_ids.insert(node.clone(), id);
    nodes.push(node);
    has_forward.push(false);
    has_reverse.push(false);
    id
}

pub(super) fn rebuild_csr<Kind>(
    node_count: usize,
    edges: &[IndexedEdge<Kind>],
) -> (Vec<u32>, Vec<u32>, Vec<u32>, Vec<u32>) {
    let mut fwd_counts = vec![0_u32; node_count];
    let mut rev_counts = vec![0_u32; node_count];
    for edge in edges {
        fwd_counts[edge.from as usize] += 1;
        rev_counts[edge.to as usize] += 1;
    }
    let fwd_offsets = prefix_sums(&fwd_counts);
    let rev_offsets = prefix_sums(&rev_counts);
    let mut fwd_cursor = fwd_offsets[..node_count].to_vec();
    let mut rev_cursor = rev_offsets[..node_count].to_vec();
    let mut fwd_ordinals = vec![0_u32; edges.len()];
    let mut rev_ordinals = vec![0_u32; edges.len()];
    for (ord, edge) in edges.iter().enumerate() {
        let ord = ord as u32;
        let f = edge.from as usize;
        fwd_ordinals[fwd_cursor[f] as usize] = ord;
        fwd_cursor[f] += 1;
        let r = edge.to as usize;
        rev_ordinals[rev_cursor[r] as usize] = ord;
        rev_cursor[r] += 1;
    }
    (fwd_offsets, fwd_ordinals, rev_offsets, rev_ordinals)
}

pub(super) fn prefix_sums(counts: &[u32]) -> Vec<u32> {
    let mut offsets = Vec::with_capacity(counts.len() + 1);
    let mut sum = 0_u32;
    offsets.push(0);
    for &count in counts {
        sum = sum.checked_add(count).expect("edge count exceeds u32::MAX");
        offsets.push(sum);
    }
    offsets
}

impl<Node, Kind> EdgeIndex<Node, Kind>
where
    Node: Clone + Eq + Hash + Ord,
    Kind: Clone + Eq + Hash + Ord,
{
    pub(crate) fn from_edges(edges: impl IntoIterator<Item = CanonicalEdge<Node, Kind>>) -> Self {
        Self::from_edges_and_nodes(edges, std::iter::empty())
    }

    pub(crate) fn from_edges_and_nodes(
        edges: impl IntoIterator<Item = CanonicalEdge<Node, Kind>>,
        nodes: impl IntoIterator<Item = Node>,
    ) -> Self {
        let mut index = Self::default();
        for node in nodes {
            let id = intern_node(
                &mut index.nodes,
                &mut index.node_ids,
                &mut index.has_forward,
                &mut index.has_reverse,
                node,
            );
            index.has_forward[id as usize] = true;
        }
        let mut seen: FxHashSet<(u32, u32, Kind)> = fx_set();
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
            if !seen.insert((from, to, edge.kind.clone())) {
                continue;
            }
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
        index
    }

    #[cfg(test)]
    pub(crate) fn forward_ordinals_of(&self, node: &Node) -> Option<&[u32]> {
        let &id = self.node_ids.get(node)?;
        self.has_forward[id as usize]
            .then(|| csr_slice(&self.forward_offsets, &self.forward_ordinals, id))
    }

    #[cfg(test)]
    pub(crate) fn reverse_ordinals_of(&self, node: &Node) -> Option<&[u32]> {
        let &id = self.node_ids.get(node)?;
        self.has_reverse[id as usize]
            .then(|| csr_slice(&self.reverse_offsets, &self.reverse_ordinals, id))
    }
}

#[cfg(debug_assertions)]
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
