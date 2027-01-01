//! A `finally` that releases runs on the way to an enclosing handler.
use super::control::{FlowState, Mode};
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

    /// The state at the points nothing can judge, with the checkouts from before the `try` that no
    /// other state brings here. The body may have released them after such a point.
    pub(super) fn unseen<S: FlowState>(&self, st: &S, mode: &Mode) -> Option<S> {
        let mut state = st.clone();
        let held = state.held_mut();
        held.retain(|id, _| mode.undecided.contains_key(id) && !self.found.contains(id));
        (!held.is_empty()).then_some(state)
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
