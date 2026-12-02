use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::IdentifierReference;

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) enum Binding {
    Local(u32),
    Unresolved(String),
}

// The flag distinguishes a fragment value from a function returning one.
pub(super) type Key = (bool, Binding);

#[derive(Default)]
pub(in crate::embedded::tags) struct FragmentBindings {
    pub(super) offsets: FxHashMap<u32, u32>,
    pub(super) keys: FxHashSet<Key>,
}

impl FragmentBindings {
    pub(super) fn binding(&self, name: &str, at: u32) -> Binding {
        self.offsets.get(&at).map_or_else(
            || Binding::Unresolved(name.to_string()),
            |offset| Binding::Local(*offset),
        )
    }

    pub(super) fn declaration(&self, at: u32) -> Binding {
        Binding::Local(self.offsets.get(&at).copied().unwrap_or(at))
    }

    pub(super) fn contains(&self, reference: &IdentifierReference<'_>, called: bool) -> bool {
        !self.keys.is_empty()
            && self.keys.contains(&(
                called,
                self.binding(reference.name.as_str(), reference.span.start),
            ))
    }
}
