use super::IndexedEdge;
use std::fmt;

mod iter;
pub use iter::EdgeNeighborsIter;

enum NeighborsInner<'a, Node, Kind> {
    Csr {
        nodes: &'a [Node],
        edges: &'a [IndexedEdge<Kind>],
        ordinals: &'a [u32],
        forward: bool,
    },
    Slice(&'a [(Node, Kind)]),
}

impl<Node, Kind> Copy for NeighborsInner<'_, Node, Kind> {}

impl<Node, Kind> Clone for NeighborsInner<'_, Node, Kind> {
    fn clone(&self) -> Self {
        *self
    }
}

/// Zero-allocation borrowed adjacency view over CSR ordinals or an overlay slice.
pub struct EdgeNeighbors<'a, Node, Kind>(NeighborsInner<'a, Node, Kind>);

impl<Node, Kind> Copy for EdgeNeighbors<'_, Node, Kind> {}

impl<Node, Kind> Clone for EdgeNeighbors<'_, Node, Kind> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<'a, Node, Kind> EdgeNeighbors<'a, Node, Kind> {
    pub(crate) fn from_csr(
        nodes: &'a [Node],
        edges: &'a [IndexedEdge<Kind>],
        ordinals: &'a [u32],
        forward: bool,
    ) -> Self {
        Self(NeighborsInner::Csr {
            nodes,
            edges,
            ordinals,
            forward,
        })
    }

    pub(crate) fn from_slice(slice: &'a [(Node, Kind)]) -> Self {
        Self(NeighborsInner::Slice(slice))
    }

    pub fn len(&self) -> usize {
        match self.0 {
            NeighborsInner::Csr { ordinals, .. } => ordinals.len(),
            NeighborsInner::Slice(slice) => slice.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn get(&self, index: usize) -> Option<(&'a Node, &'a Kind)> {
        match self.0 {
            NeighborsInner::Csr {
                nodes,
                edges,
                ordinals,
                forward,
            } => {
                let edge = &edges[*ordinals.get(index)? as usize];
                let node_id = if forward { edge.to } else { edge.from };
                Some((&nodes[node_id as usize], &edge.kind))
            }
            NeighborsInner::Slice(slice) => slice.get(index).map(|(n, k)| (n, k)),
        }
    }

    pub fn first(&self) -> Option<(&'a Node, &'a Kind)> {
        self.get(0)
    }

    pub fn contains(&self, item: &(Node, Kind)) -> bool
    where
        Node: PartialEq,
        Kind: PartialEq,
    {
        self.iter().any(|(n, k)| n == &item.0 && k == &item.1)
    }

    pub fn iter(&self) -> EdgeNeighborsIter<'a, Node, Kind> {
        EdgeNeighborsIter::new(*self)
    }
}

impl<Node: fmt::Debug, Kind: fmt::Debug> fmt::Debug for EdgeNeighbors<'_, Node, Kind> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl<Node: PartialEq, Kind: PartialEq> PartialEq for EdgeNeighbors<'_, Node, Kind> {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len() && self.iter().eq(other.iter())
    }
}

impl<Node: Eq, Kind: Eq> Eq for EdgeNeighbors<'_, Node, Kind> {}

impl<Node: PartialEq, Kind: PartialEq> PartialEq<[(Node, Kind)]> for EdgeNeighbors<'_, Node, Kind> {
    fn eq(&self, other: &[(Node, Kind)]) -> bool {
        self.len() == other.len()
            && self
                .iter()
                .zip(other)
                .all(|((a, b), (c, d))| a == c && b == d)
    }
}

impl<Node: PartialEq, Kind: PartialEq> PartialEq<&[(Node, Kind)]>
    for EdgeNeighbors<'_, Node, Kind>
{
    fn eq(&self, other: &&[(Node, Kind)]) -> bool {
        *self == **other
    }
}

impl<Node: PartialEq, Kind: PartialEq> PartialEq<Vec<(Node, Kind)>>
    for EdgeNeighbors<'_, Node, Kind>
{
    fn eq(&self, other: &Vec<(Node, Kind)>) -> bool {
        *self == other.as_slice()
    }
}

impl<'a, Node, Kind> IntoIterator for EdgeNeighbors<'a, Node, Kind> {
    type Item = (&'a Node, &'a Kind);
    type IntoIter = EdgeNeighborsIter<'a, Node, Kind>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, Node, Kind> IntoIterator for &EdgeNeighbors<'a, Node, Kind> {
    type Item = (&'a Node, &'a Kind);
    type IntoIter = EdgeNeighborsIter<'a, Node, Kind>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
