//! A `finally` that releases runs on the way to an enclosing handler.
use super::control::FlowState;
use std::collections::{BTreeMap, BTreeSet};

/// What the `finally` of one `try` did with the checkouts that it found held.
#[derive(Default)]
pub(super) struct Cleanup {
    found: BTreeSet<usize>,
    kept: BTreeSet<usize>,
}

impl Cleanup {
    /// Notes a state that reaches the cleanup.
    pub(super) fn reaches<S: FlowState>(&mut self, st: &mut S) {
        self.found.extend(st.held_mut().keys());
    }

    /// Notes a state that leaves it.
    pub(super) fn leaves<S: FlowState>(&mut self, st: &mut S) {
        self.kept.extend(st.held_mut().keys());
    }

    /// Takes back what was noted since `before` about the checkouts that the cleanup always
    /// releases: an error from a point nothing can judge passes through it.
    pub(super) fn forget(
        &self,
        undecided: &mut BTreeMap<usize, BTreeSet<String>>,
        before: &BTreeMap<usize, BTreeSet<String>>,
    ) {
        for id in &self.found - &self.kept {
            match before.get(&id) {
                Some(passed) => undecided.insert(id, passed.clone()),
                None => undecided.remove(&id),
            };
        }
    }
}
