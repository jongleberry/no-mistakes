use super::{CanonicalEdge, EdgeIndex, EdgeNeighbors};
use crate::fx::{fx_map, fx_set, FxHashMap, FxHashSet};
use std::hash::Hash;

/// Incremental overlay storing only nodes touched by lazy Vitest setup edges.
///
/// The base [`EdgeIndex`] is borrowed rather than cloned, so untouched nodes
/// incur zero extra memory.
#[derive(Debug, Clone)]
pub(crate) struct SetupEdgeOverlay<Node, Kind> {
    added: Vec<CanonicalEdge<Node, Kind>>,
    forward_overrides: FxHashMap<Node, Vec<(Node, Kind)>>,
    reverse_overrides: FxHashMap<Node, Vec<(Node, Kind)>>,
}

impl<Node, Kind> Default for SetupEdgeOverlay<Node, Kind> {
    fn default() -> Self {
        Self {
            added: Vec::new(),
            forward_overrides: fx_map(),
            reverse_overrides: fx_map(),
        }
    }
}

impl<Node, Kind> SetupEdgeOverlay<Node, Kind>
where
    Node: Clone + Eq + Hash + Ord,
    Kind: Clone + Eq + Hash + Ord,
{
    pub(crate) fn from_setup_edges<K: Ord>(
        base: &EdgeIndex<Node, Kind>,
        setup: Vec<CanonicalEdge<Node, Kind>>,
        mut key: impl FnMut(&(Node, Kind)) -> K,
    ) -> Self {
        if setup.is_empty() {
            return Self::default();
        }
        let mut seen: FxHashSet<(Node, Node, Kind)> = fx_set();
        let mut added = Vec::new();
        let mut forward_overrides: FxHashMap<Node, Vec<(Node, Kind)>> = fx_map();
        let mut reverse_overrides: FxHashMap<Node, Vec<(Node, Kind)>> = fx_map();
        let mut modified_forward: FxHashSet<Node> = fx_set();
        let mut modified_reverse: FxHashSet<Node> = fx_set();

        for edge in setup {
            if !base.contains_forward(&edge.to) {
                forward_overrides.entry(edge.to.clone()).or_default();
            }
            if base.has_edge(&edge.from, &edge.to, &edge.kind) {
                continue;
            }
            if !seen.insert((edge.from.clone(), edge.to.clone(), edge.kind.clone())) {
                continue;
            }
            let from_list = forward_overrides
                .entry(edge.from.clone())
                .or_insert_with(|| seed_from(base.forward_neighbors(&edge.from)));
            from_list.push((edge.to.clone(), edge.kind.clone()));
            modified_forward.insert(edge.from.clone());

            let to_list = reverse_overrides
                .entry(edge.to.clone())
                .or_insert_with(|| seed_from(base.reverse_neighbors(&edge.to)));
            to_list.push((edge.from.clone(), edge.kind.clone()));
            modified_reverse.insert(edge.to.clone());
            added.push(edge);
        }
        for node in modified_forward {
            if let Some(list) = forward_overrides.get_mut(&node) {
                list.sort_by_cached_key(&mut key);
                list.dedup();
            }
        }
        for node in modified_reverse {
            if let Some(list) = reverse_overrides.get_mut(&node) {
                list.sort_by_cached_key(&mut key);
                list.dedup();
            }
        }
        Self {
            added,
            forward_overrides,
            reverse_overrides,
        }
    }
}

fn seed_from<Node: Clone, Kind: Clone>(
    neighbors: Option<EdgeNeighbors<'_, Node, Kind>>,
) -> Vec<(Node, Kind)> {
    neighbors
        .into_iter()
        .flatten()
        .map(|(n, k)| (n.clone(), k.clone()))
        .collect()
}

/// Borrowed traversal view combining the base CSR index with an optional setup overlay.
pub(crate) struct TraversalEdges<'a, Node, Kind> {
    base: &'a EdgeIndex<Node, Kind>,
    overlay: Option<&'a SetupEdgeOverlay<Node, Kind>>,
    forward: bool,
}

impl<Node, Kind> Copy for TraversalEdges<'_, Node, Kind> {}

impl<Node, Kind> Clone for TraversalEdges<'_, Node, Kind> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<'a, Node, Kind> TraversalEdges<'a, Node, Kind>
where
    Node: Clone + Eq + Hash + Ord,
    Kind: Clone + Eq + Hash + Ord,
{
    pub(crate) fn new(
        base: &'a EdgeIndex<Node, Kind>,
        overlay: Option<&'a SetupEdgeOverlay<Node, Kind>>,
    ) -> Self {
        Self {
            base,
            overlay,
            forward: true,
        }
    }

    pub(crate) fn reverse_view(self) -> Self {
        Self {
            forward: false,
            ..self
        }
    }

    pub(crate) fn neighbors(&self, node: &Node) -> Option<EdgeNeighbors<'a, Node, Kind>> {
        if self.forward {
            self.forward_neighbors(node)
        } else {
            self.reverse_neighbors(node)
        }
    }

    pub(crate) fn forward_neighbors(&self, node: &Node) -> Option<EdgeNeighbors<'a, Node, Kind>> {
        if let Some(list) = self.overlay.and_then(|o| o.forward_overrides.get(node)) {
            return Some(EdgeNeighbors::from_slice(list));
        }
        self.base.forward_neighbors(node)
    }

    pub(crate) fn reverse_neighbors(&self, node: &Node) -> Option<EdgeNeighbors<'a, Node, Kind>> {
        if let Some(list) = self.overlay.and_then(|o| o.reverse_overrides.get(node)) {
            return Some(EdgeNeighbors::from_slice(list));
        }
        self.base.reverse_neighbors(node)
    }

    pub(crate) fn contains_forward(&self, node: &Node) -> bool {
        self.overlay
            .is_some_and(|o| o.forward_overrides.contains_key(node))
            || self.base.contains_forward(node)
    }

    pub(crate) fn contains_reverse(&self, node: &Node) -> bool {
        self.overlay
            .is_some_and(|o| o.reverse_overrides.contains_key(node))
            || self.base.contains_reverse(node)
    }

    pub(crate) fn forward_keys(&self) -> impl Iterator<Item = &'a Node> {
        let base = self.base;
        let extra = self
            .overlay
            .into_iter()
            .flat_map(|o| o.forward_overrides.keys())
            .filter(move |node| !base.contains_forward(node));
        base.forward_keys().chain(extra)
    }

    pub(crate) fn reverse_keys(&self) -> impl Iterator<Item = &'a Node> {
        let base = self.base;
        let extra = self
            .overlay
            .into_iter()
            .flat_map(|o| o.reverse_overrides.keys())
            .filter(move |node| !base.contains_reverse(node));
        base.reverse_keys().chain(extra)
    }

    pub(crate) fn iter_edges(&self) -> impl Iterator<Item = (&'a Node, &'a Node, &'a Kind)> {
        let extra = self
            .overlay
            .into_iter()
            .flat_map(|o| o.added.iter())
            .map(|edge| (&edge.from, &edge.to, &edge.kind));
        self.base.iter_edges().chain(extra)
    }
}
