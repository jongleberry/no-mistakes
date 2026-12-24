//! What a block leaves behind: whether it falls through, and the states that return.
use super::control::{FlowState, Mode};
use super::exits::merge_opt_state;
use std::collections::BTreeSet;

pub(super) struct FlowOut<S> {
    pub(super) fell_through: bool,
    pub(super) returns: Option<S>,
    /// The checkouts held after some statement of the block itself, not only inside one of them.
    pub(super) seen: BTreeSet<usize>,
    /// The state after each such statement, with only the undecided checkouts held.
    pub(super) undecided: Option<S>,
}

impl<S: FlowState> FlowOut<S> {
    pub(super) fn normal() -> Self {
        Self {
            fell_through: true,
            returns: None,
            seen: BTreeSet::new(),
            undecided: None,
        }
    }

    pub(super) fn see(&mut self, mode: &Mode, st: &mut S) {
        self.seen.extend(st.held_mut().keys());
        let undecided = |id: &usize| mode.undecided.contains_key(id);
        if st.held_mut().keys().any(undecided) {
            let mut state = st.clone();
            state.held_mut().retain(|id, _| undecided(id));
            state.deferred_mut().passed.clone_from(&mode.undecided);
            merge_opt_state(&mut self.undecided, Some(state));
        }
    }
}

pub(super) fn finish_scope<S: FlowState>(
    out: FlowOut<S>,
    propagates_return: bool,
    st: &mut S,
) -> FlowOut<S> {
    if propagates_return || (!out.fell_through && out.returns.is_none()) {
        return out;
    }
    if let Some(ret) = out.returns {
        *st = if out.fell_through {
            S::join_states(st.clone(), ret)
        } else {
            ret
        };
    }
    FlowOut::normal()
}

pub(super) fn fall_through<S: FlowState>(
    next: Option<S>,
    returns: Option<S>,
    st: &mut S,
) -> FlowOut<S> {
    let fell_through = next.is_some();
    if let Some(next) = next {
        *st = next;
    }
    FlowOut {
        fell_through,
        returns,
        ..FlowOut::normal()
    }
}
