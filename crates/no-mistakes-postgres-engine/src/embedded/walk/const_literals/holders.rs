//! The classified contents of `const` object and array variables handed to
//! helpers, per scope.

use super::{BindingState, HashMap, HashSet, LiteralObjects};
use crate::embedded::helpers::SiteArg;

impl LiteralObjects {
    /// A binding goes mutable in the scope that owns it, never in a flat
    /// file-wide set: a `let` inside one function says nothing about a
    /// same-named constant in a sibling.
    pub(in crate::embedded::walk) fn note_mutable_holder(
        &mut self,
        scopes: &[HashMap<String, BindingState>],
        name: &str,
    ) {
        for (frame, scope) in self.mutable_holders.iter_mut().zip(scopes).rev() {
            if scope.contains_key(name) {
                frame.insert(name.to_string());
                return;
            }
        }
    }
    /// Whether the binding `name` resolves to here is rebindable.
    pub(in crate::embedded::walk) fn is_mutable_holder(
        &self,
        scopes: &[HashMap<String, BindingState>],
        name: &str,
    ) -> bool {
        for (frame, scope) in self.mutable_holders.iter().zip(scopes).rev() {
            if scope.contains_key(name) {
                return frame.contains(name);
            }
        }
        false
    }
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
        self.holder_aliases
            .push((depth, copy.to_string(), source.to_string()));
        self.alias_adjacency
            .entry(copy.to_string())
            .or_default()
            .push(source.to_string());
        self.alias_adjacency
            .entry(source.to_string())
            .or_default()
            .push(copy.to_string());
    }
    /// The bindings one share edge away from `name`: the component queries
    /// expand neighbors through this index instead of scanning every edge.
    pub(in crate::embedded::walk) fn alias_neighbors(&self, name: &str) -> &[String] {
        self.alias_adjacency.get(name).map_or(&[], Vec::as_slice)
    }
    /// Drop the edges whose owning scope popped, rebuilding the index so a
    /// sibling scope later reaching the same depth never revives one.
    pub(super) fn retain_live_aliases(&mut self) {
        let live = self.holders.len();
        self.holder_aliases.retain(|(depth, ..)| *depth < live);
        self.alias_adjacency.clear();
        for (_, copy, source) in &self.holder_aliases {
            self.alias_adjacency
                .entry(copy.clone())
                .or_default()
                .push(source.clone());
            self.alias_adjacency
                .entry(source.clone())
                .or_default()
                .push(copy.clone());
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
            for other in self.alias_neighbors(&current).to_vec() {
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
    /// A rebinding of the name leaves what it holds unproven: the record is
    /// unreadable until a later replacement classifies it again. Unlike a
    /// mutation this reaches only the binding itself, never its aliases.
    pub(in crate::embedded::walk) fn invalidate_holder(
        &mut self,
        scopes: &[HashMap<String, BindingState>],
        name: &str,
    ) {
        for (frame, scope) in self.holders.iter_mut().zip(scopes).rev() {
            if scope.contains_key(name) {
                if let Some(entry) = frame.get_mut(name) {
                    *entry = Holder::Unreadable;
                }
                return;
            }
        }
    }
    pub(in crate::embedded::walk) fn holder_entry<'a>(
        &'a self,
        scopes: &'a [HashMap<String, BindingState>],
        name: &str,
    ) -> Option<&'a Holder> {
        for (frame, scope) in self.holders.iter().zip(scopes).rev() {
            if scope.contains_key(name) {
                return frame.get(name);
            }
        }
        None
    }
    /// The classified contents of a `const` object or array variable, when it
    /// holds fragment-shaped content. `Some(None)` is one the analysis cannot
    /// read: it must not reach a helper as a plain value.
    pub(in crate::embedded::walk) fn holder(
        &self,
        scopes: &[HashMap<String, BindingState>],
        name: &str,
    ) -> Option<Option<SiteArg>> {
        if self.poisoned.contains(name) {
            return self.holder_entry(scopes, name).map(|_| None);
        }
        match self.holder_entry(scopes, name) {
            Some(Holder::Arg(arg)) => Some(Some(arg.clone())),
            Some(Holder::Unreadable) => Some(None),
            None => None,
        }
    }
    pub(in crate::embedded::walk) fn forget_holder(&mut self, scope_index: usize, name: &str) {
        if let Some(frame) = self.holders.get_mut(scope_index) {
            frame.remove(name);
        }
    }
    pub(in crate::embedded::walk) fn note_holder(
        &mut self,
        scope_index: usize,
        name: &str,
        holder: Holder,
    ) {
        if let Some(frame) = self.holders.get_mut(scope_index) {
            frame.insert(name.to_string(), holder);
        }
    }
}

/// What a `const` object or array in a variable holds for a helper call:
/// the classified value, or a marker that it holds fragment-shaped content
/// the analysis cannot read. [`SiteArg::OpenObject`] covers a spread.
#[derive(Clone)]
pub(in crate::embedded::walk) enum Holder {
    Arg(SiteArg),
    Unreadable,
}
