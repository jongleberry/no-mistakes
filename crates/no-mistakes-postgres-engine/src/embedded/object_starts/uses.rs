//! Whether a constant object still holds the `text` it was written with.
//!
//! The whole file is seen before this is judged, because a function can change an
//! object that is written further down or used earlier.

use super::KnownStart;
use crate::fx::{FxHashMap, FxHashSet};
use std::collections::BTreeMap;

/// Objects are known by the offset of their declaration.
#[derive(Default)]
pub(super) struct Uses {
    /// How often each object is named, less the uses that cannot change its `text`.
    other: FxHashMap<u32, i32>,
    changed: FxHashSet<u32>,
    /// Names used where no declaration was seen yet.
    unresolved: FxHashSet<String>,
    queries: Vec<((u32, u32), u32, String)>,
}

impl Uses {
    pub(super) fn seen(&mut self, id: u32) {
        *self.other.entry(id).or_default() += 1;
    }

    /// Takes back one `seen`: a query, or a member that is not a new `text`.
    pub(super) fn harmless(&mut self, id: u32) {
        *self.other.entry(id).or_default() -= 1;
    }

    pub(super) fn changed(&mut self, id: u32) {
        self.changed.insert(id);
    }

    pub(super) fn unresolved(&mut self, name: &str) {
        if !self.unresolved.contains(name) {
            self.unresolved.insert(name.to_string());
        }
    }

    pub(super) fn query(&mut self, span: (u32, u32), id: u32, name: &str) {
        self.queries.push((span, id, name.to_string()));
    }

    /// Forget a text that was changed. One that may have been changed, through
    /// another name or in a function that got the object, is not complete.
    pub(super) fn apply(&self, found: &mut BTreeMap<(u32, u32), KnownStart>) {
        for (span, id, name) in &self.queries {
            if self.changed.contains(id) {
                found.remove(span);
            } else if self.other.get(id).is_some_and(|other| *other != 0)
                || self.unresolved.contains(name)
            {
                if let Some(start) = found.get_mut(span) {
                    start.complete.clear();
                }
            }
        }
    }
}
