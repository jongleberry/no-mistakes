//! What a block leaves behind: whether it falls through, and the states that return.
use super::super::model::StmtIr;
use super::control::{FlowState, Mode};
use super::exits::merge_opt_state;
use std::collections::{BTreeMap, BTreeSet};

/// The state before a statement that has others inside, and what was undecided until then.
pub(super) struct Before<S> {
    state: S,
    undecided: BTreeMap<usize, BTreeSet<String>>,
}

impl<S: FlowState> Before<S> {
    pub(super) fn nested(mode: &Mode, stmt: &StmtIr, st: &mut S) -> Option<Self> {
        let nests = matches!(
            stmt,
            StmtIr::Block { .. }
                | StmtIr::Branch { .. }
                | StmtIr::Loop { .. }
                | StmtIr::Try { .. }
                | StmtIr::ScopedAcquire { .. }
        );
        (nests && !st.held_mut().is_empty()).then(|| Self {
            state: st.clone(),
            undecided: mode.undecided.clone(),
        })
    }
}

pub(super) struct FlowOut<S> {
    pub(super) fell_through: bool,
    pub(super) returns: Option<S>,
    /// The checkouts held after some statement of the block itself, not only inside one of them.
    pub(super) seen: BTreeSet<usize>,
    /// The states around its statements, with only the undecided checkouts held.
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

    /// Notes the checkouts that were held before a statement and at an undecided point inside it,
    /// also when the statement releases them after that point.
    pub(super) fn see_inside(&mut self, mode: &Mode, before: Option<Before<S>>) {
        let Some(Before {
            mut state,
            undecided,
        }) = before
        else {
            return;
        };
        let noted = |id: &usize| {
            let point = mode.undecided.get(id);
            point.is_some() && point != undecided.get(id)
        };
        state.held_mut().retain(|id, _| noted(id));
        if !state.held_mut().is_empty() {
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
