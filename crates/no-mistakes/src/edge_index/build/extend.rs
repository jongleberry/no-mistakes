use super::super::adjacency::{push_neighbor, remember_pair, seed_known_targets, Adjacency};
use super::super::{CanonicalEdge, EdgeIndex};
use crate::fx::{fx_map_with_capacity, FxHashMap, FxHashSet};
use std::hash::Hash;

impl<Node, Kind> EdgeIndex<Node, Kind>
where
    Node: Clone + Eq + Hash + Ord,
    Kind: Clone + Eq + Hash + Ord,
{
    /// The base adjacency already uses this key. Preserve its ordinals and
    /// isolated nodes, and sort only lists touched by the lazy setup edges.
    pub(crate) fn with_setup_edges<K: Ord>(
        &self,
        setup: Vec<CanonicalEdge<Node, Kind>>,
        mut key: impl FnMut(&(Node, Kind)) -> K,
    ) -> Self {
        let mut index = Self {
            edges: Vec::with_capacity(self.edges.len() + setup.len()),
            forward: self.forward.clone(),
            reverse: self.reverse.clone(),
        };
        index.edges.extend_from_slice(&self.edges);
        let mut sources = crate::fx::fx_set();
        let mut targets = crate::fx::fx_set();
        for edge in &setup {
            sources.insert(edge.from.clone());
            targets.insert(edge.to.clone());
        }
        index.extend_edges_preserving_ordinals(setup);
        for source in sources {
            index
                .forward
                .entry(source)
                .or_default()
                .sort_by_cached_key(&mut key);
        }
        for target in targets {
            index.forward.entry(target.clone()).or_default();
            index
                .reverse
                .entry(target)
                .or_default()
                .sort_by_cached_key(&mut key);
        }
        index
    }

    /// Append edges without renumbering existing canonical ordinals.
    ///
    /// Callers that need a domain-specific adjacency order can sort it after
    /// this operation; ordinals intentionally retain base edges before new
    /// edges, matching reconstruction through [`Self::from_edges_and_nodes`].
    pub(crate) fn extend_edges_preserving_ordinals(
        &mut self,
        edges: impl IntoIterator<Item = CanonicalEdge<Node, Kind>>,
    ) {
        let edges = edges.into_iter();
        let (lower, upper) = edges.size_hint();
        let mut known_by_source = fx_map_with_capacity(upper.unwrap_or(lower));
        for edge in edges {
            if !record_unknown_pair(
                &mut known_by_source,
                &self.forward,
                &edge.from,
                &edge.to,
                &edge.kind,
            ) {
                continue;
            }
            let ordinal = self.edges.len();
            let CanonicalEdge { from, to, kind } = edge;
            push_neighbor(
                &mut self.forward,
                &from,
                (to.clone(), kind.clone()),
                ordinal,
            );
            push_neighbor(
                &mut self.reverse,
                &to,
                (from.clone(), kind.clone()),
                ordinal,
            );
            self.edges.push(CanonicalEdge { from, to, kind });
        }
    }
}

fn record_unknown_pair<Node, Kind>(
    known_by_source: &mut FxHashMap<Node, FxHashMap<Node, FxHashSet<Kind>>>,
    forward: &FxHashMap<Node, Adjacency<Node, Kind>>,
    from: &Node,
    to: &Node,
    kind: &Kind,
) -> bool
where
    Node: Clone + Eq + Hash,
    Kind: Clone + Eq + Hash,
{
    if let Some(known) = known_by_source.get_mut(from) {
        return remember_pair(known, to, kind);
    }
    let seeded = seed_known_targets(forward.get(from));
    let known = known_by_source.entry(from.clone()).or_insert(seeded);
    remember_pair(known, to, kind)
}
