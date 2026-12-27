impl<Node, Kind> SetupEdgeOverlay<Node, Kind>
where
    Node: Clone + Eq + Hash + Ord,
    Kind: Clone + Eq + Hash + Ord,
{
    /// Withdraw superseded base edges in both directions. Callers supply only
    /// removals disjoint from additions so the overlay keeps one edge per pair.
    pub(crate) fn remove_base_edges(
        &mut self,
        base: &EdgeIndex<Node, Kind>,
        removed: impl IntoIterator<Item = CanonicalEdge<Node, Kind>>,
    ) {
        for edge in removed {
            self.forward_overrides
                .entry(edge.from.clone())
                .or_insert_with(|| seed_from(base.forward_neighbors(&edge.from)))
                .retain(|(to, kind)| to != &edge.to || kind != &edge.kind);
            self.reverse_overrides
                .entry(edge.to.clone())
                .or_insert_with(|| seed_from(base.reverse_neighbors(&edge.to)))
                .retain(|(from, kind)| from != &edge.from || kind != &edge.kind);
        }
    }
}

impl<'a, Node, Kind> TraversalEdges<'a, Node, Kind>
where
    Node: Clone + Eq + Hash + Ord,
    Kind: Clone + Eq + Hash + Ord,
{
    pub(crate) fn iter_edges(&self) -> impl Iterator<Item = (&'a Node, &'a Node, &'a Kind)> {
        let overlay = self.overlay;
        let extra = overlay
            .into_iter()
            .flat_map(|o| o.added.iter())
            .map(|edge| (&edge.from, &edge.to, &edge.kind));
        self.base
            .iter_edges()
            .filter(move |(from, to, kind)| {
                overlay
                    .and_then(|o| o.forward_overrides.get(*from))
                    .is_none_or(|row| row.iter().any(|(n, k)| n == *to && k == *kind))
            })
            .chain(extra)
    }
}
