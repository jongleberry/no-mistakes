use std::cmp::Ordering;
use std::hash::Hash;

use crate::fx::{fx_map, FxHashMap};

mod adjacency;
mod aliases;
mod build;
mod overlay;
mod prepared;
mod queries;
mod traversal;

pub use adjacency::EdgeNeighbors;
pub(crate) use aliases::NodeAliases;
pub(crate) use overlay::{SetupEdgeOverlay, TraversalEdges};
pub(crate) use prepared::PreparedRelationshipIndex;

#[cfg(test)]
mod test_support;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests_extend;

/// One canonical, typed relationship in a request-scoped edge index.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct CanonicalEdge<Node, Kind> {
    pub(crate) from: Node,
    pub(crate) to: Node,
    pub(crate) kind: Kind,
}

impl<Node, Kind> CanonicalEdge<Node, Kind> {
    pub(crate) fn new(from: Node, to: Node, kind: Kind) -> Self {
        Self { from, to, kind }
    }
}

/// One edge stored by dense node indices so endpoints are not duplicated per edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct IndexedEdge<Kind> {
    pub(crate) from: u32,
    pub(crate) to: u32,
    pub(crate) kind: Kind,
}

/// Direction used when projecting relationships from an [`EdgeIndex`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EdgeDirection {
    Dependencies,
    Dependents,
    Both,
}

/// Compact CSR edge index: each distinct node and each unique edge is stored once.
///
/// `edges` retains canonical first-seen / flattened ordinals. `forward_ordinals`
/// and `reverse_ordinals` store `u32` indices into `edges` sorted independently
/// per node for deterministic walks without copying node payloads.
#[derive(Debug, Clone)]
pub(crate) struct EdgeIndex<Node, Kind> {
    nodes: Vec<Node>,
    node_ids: FxHashMap<Node, u32>,
    has_forward: Vec<bool>,
    has_reverse: Vec<bool>,
    edges: Vec<IndexedEdge<Kind>>,
    forward_offsets: Vec<u32>,
    forward_ordinals: Vec<u32>,
    reverse_offsets: Vec<u32>,
    reverse_ordinals: Vec<u32>,
}

impl<Node, Kind> Default for EdgeIndex<Node, Kind> {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            node_ids: fx_map(),
            has_forward: Vec::new(),
            has_reverse: Vec::new(),
            edges: Vec::new(),
            forward_offsets: Vec::new(),
            forward_ordinals: Vec::new(),
            reverse_offsets: Vec::new(),
            reverse_ordinals: Vec::new(),
        }
    }
}

pub(crate) fn csr_slice<'a>(offsets: &[u32], ordinals: &'a [u32], id: u32) -> &'a [u32] {
    let i = id as usize;
    if i + 1 >= offsets.len() {
        return &[];
    }
    let start = offsets[i] as usize;
    let end = offsets[i + 1] as usize;
    &ordinals[start..end]
}

impl<Node, Kind> EdgeIndex<Node, Kind>
where
    Node: Clone + Eq + Hash + Ord,
    Kind: Clone + Eq + Hash + Ord,
{
    pub(crate) fn sort_adjacency_by(
        &mut self,
        mut compare: impl FnMut(&(&Node, &Kind), &(&Node, &Kind)) -> Ordering,
    ) {
        build::sort_csr_by(self, &mut compare);
    }

    pub(crate) fn sort_adjacency_by_cached_key<K: Ord>(
        &mut self,
        mut key: impl FnMut(&(&Node, &Kind)) -> K,
    ) {
        build::sort_csr_by_cached_key(self, &mut key);
    }
}
