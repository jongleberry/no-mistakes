//! The share-edge index for copied and contained objects: one object behind
//! every aliased name, so a mutation through any of them reaches them all.

use super::holders::Holder;
use super::{BindingState, HashMap, HashSet, LiteralObjects};

impl LiteralObjects {
    /// One alias edge, owned by the deeper of the two bindings' scopes so it
    /// dies when that scope pops instead of chaining same-named bindings in
    /// sibling functions into one mutation component.
    pub(in crate::embedded::walk) fn push_holder_alias(
        &mut self,
        scopes: &[HashMap<String, BindingState>],
        copy: &str,
        source: &str,
    ) {
        let depth_of = |name: &str| {
            scopes
                .iter()
                .rposition(|scope| scope.contains_key(name))
                .unwrap_or(scopes.len() - 1)
        };
        let depth = depth_of(copy).max(depth_of(source));
        let id = self.alias_edges.len();
        self.alias_edges
            .push(Some((copy.to_string(), source.to_string())));
        self.alias_adjacency
            .entry(copy.to_string())
            .or_default()
            .insert(id);
        self.alias_adjacency
            .entry(source.to_string())
            .or_default()
            .insert(id);
        if self.alias_depths.len() <= depth {
            self.alias_depths.resize_with(depth + 1, Vec::new);
        }
        self.alias_depths[depth].push(id);
    }
    /// Every binding one share edge away from `name`: the component queries
    /// expand neighbors through this index instead of scanning every edge.
    pub(in crate::embedded::walk) fn for_each_alias_neighbor(
        &self,
        name: &str,
        on: &mut impl FnMut(&str),
    ) {
        let Some(ids) = self.alias_adjacency.get(name) else {
            return;
        };
        for &id in ids {
            let Some((copy, source)) = &self.alias_edges[id] else {
                continue;
            };
            on(if copy == name { source } else { copy });
        }
    }
    /// Drop the edges whose owning scope popped — exactly the departing
    /// depths' own groups, so a scope exit costs the edges it retires
    /// instead of every edge in the file, and a sibling scope later
    /// reaching the same depth never revives one.
    pub(super) fn retain_live_aliases(&mut self) {
        let live = self.holders.len();
        if live >= self.alias_depths.len() {
            return;
        }
        for ids in self.alias_depths.drain(live..) {
            for id in ids {
                let Some((copy, source)) = self.alias_edges[id].take() else {
                    continue;
                };
                for name in [copy, source] {
                    let empty = match self.alias_adjacency.get_mut(&name) {
                        Some(set) => {
                            set.remove(&id);
                            set.is_empty()
                        }
                        None => false,
                    };
                    if empty {
                        self.alias_adjacency.remove(&name);
                    }
                }
            }
        }
    }
    pub(in crate::embedded::walk) fn poison_holder(
        &mut self,
        scopes: &[HashMap<String, BindingState>],
        name: &str,
    ) {
        // A copy is the one object behind every one of its names, so a
        // mutation through any alias reaches the records of them all.
        let mut tainted = vec![name.to_string()];
        let mut seen: HashSet<String> = std::iter::once(name.to_string()).collect();

        let mut at = 0;
        while at < tainted.len() {
            let current = tainted[at].clone();
            at += 1;
            let mut neighbors = Vec::new();
            self.for_each_alias_neighbor(&current, &mut |name| neighbors.push(name.to_string()));
            for other in neighbors {
                if seen.insert(other.clone()) {
                    tainted.push(other);
                }
            }
        }
        // Every binding of the name goes, not only the nearest: the alias
        // edges are written by name, so a shadowed binding of the source in
        // an inner scope must not shield the outer object the copy actually
        // shares. Poisoning the shadow too is the safe direction — what is
        // not proven at the use reports as unresolved either way.
        for name in &tainted {
            for (frame, scope) in self.holders.iter_mut().zip(scopes).rev() {
                if scope.contains_key(name) {
                    if let Some(entry) = frame.get_mut(name) {
                        *entry = Holder::Unreadable;
                    }
                }
            }
        }
    }
}
