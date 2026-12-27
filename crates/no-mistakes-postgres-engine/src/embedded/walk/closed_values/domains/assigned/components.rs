//! Sharing components, computed once after the edges resolve: a capture
//! check is one lookup, never a traversal of the whole sharing vector.

use crate::fx::FxHashMap;

/// One share edge endpoint pair: scope and binding name on each side.
pub(super) type ShareEdge = ((usize, String), (usize, String));

/// Connected components over the share edges with each one's mutation flag
/// precomputed: per-read queries look up instead of traversing, so many
/// captured reads over many aliases stay linear in the edge count.
pub(super) struct Components {
    /// Scope-indexed, then name: the component a binding belongs to, for
    /// bindings at least one share edge touches.
    ids: FxHashMap<usize, FxHashMap<String, usize>>,
    earliest_scope: Vec<usize>,
    mutated: Vec<bool>,
    escaped: Vec<u32>,
}

fn root(parent: &mut [usize], mut at: usize) -> usize {
    while parent[at] != at {
        parent[at] = parent[parent[at]];
        at = parent[at];
    }
    at
}

impl Components {
    pub(super) fn build(shares: &[ShareEdge]) -> Self {
        let mut ids: FxHashMap<usize, FxHashMap<String, usize>> = FxHashMap::default();
        let mut parent: Vec<usize> = Vec::new();
        let mut edges = Vec::with_capacity(shares.len());
        for (copy, source) in shares {
            let mut intern = |node: &(usize, String)| {
                *ids.entry(node.0)
                    .or_default()
                    .entry(node.1.clone())
                    .or_insert_with(|| {
                        parent.push(parent.len());
                        parent.len() - 1
                    })
            };
            edges.push((intern(copy), intern(source)));
        }
        for (a, b) in edges {
            let (a, b) = (root(&mut parent, a), root(&mut parent, b));
            if a != b {
                parent[a] = b;
            }
        }
        // Scope indices increase in visit order. The first scope in the
        // component decides which loops can carry the object across iterations.
        let mut earliest_scope = vec![usize::MAX; parent.len()];
        for (&scope, names) in &mut ids {
            for node in names.values_mut() {
                *node = root(&mut parent, *node);
                earliest_scope[*node] = earliest_scope[*node].min(scope);
            }
        }
        Self {
            ids,
            earliest_scope,
            mutated: vec![false; parent.len()],
            escaped: vec![u32::MAX; parent.len()],
        }
    }

    pub(super) fn object(&self, scope: usize, name: &str) -> super::fragment_writes::Object {
        use super::fragment_writes::Object;
        match self.ids.get(&scope).and_then(|names| names.get(name)) {
            Some(&id) => Object::Shared(id),
            None => Object::Local(scope, name.to_owned()),
        }
    }

    pub(super) fn earliest_scope(&self, scope: usize, name: &str) -> usize {
        self.ids
            .get(&scope)
            .and_then(|names| names.get(name))
            .map_or(scope, |&id| self.earliest_scope[id])
    }

    pub(super) fn record_effects(&mut self, scopes: &[super::Scope]) {
        for (&scope, names) in &self.ids {
            for (name, &id) in names {
                self.mutated[id] |= scopes[scope].mutated.contains(name);
                if let Some(&first) = scopes[scope].escaped.get(name) {
                    self.escaped[id] = self.escaped[id].min(first);
                }
            }
        }
    }

    pub(super) fn first_escape(&self, scope: usize, name: &str) -> Option<u32> {
        self.ids
            .get(&scope)?
            .get(name)
            .map(|&component| self.escaped[component])
    }

    /// The precomputed answer for one binding, when a share edge touches it:
    /// whether any binding in its component is mutated.
    pub(super) fn mutated(&self, scope: usize, name: &str) -> Option<bool> {
        self.ids
            .get(&scope)
            .and_then(|names| names.get(name))
            .map(|&component| self.mutated[component])
    }
}
