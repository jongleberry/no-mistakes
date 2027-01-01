//! Which statements an error can leave, and with which checkouts held.
use super::super::model::{NativeLang, StmtIr};
use super::control::{FlowState, Mode};
use std::collections::BTreeSet;

/// The state that an error can carry from before `stmt`. Swift marks each throwing call with
/// `try`. Elsewhere any call can throw, but it is taken to succeed while a handler or `finally`
/// body still has to release what was held when it began. A compound statement throws through its
/// parts, and a release that fails is still taken to end the hold.
pub(super) fn raised_before<S: FlowState>(mode: &mut Mode, stmt: &StmtIr, st: &S) -> Option<S> {
    let marks_calls = mode.lang == NativeLang::Swift;
    let marked = match stmt {
        StmtIr::Throw => true,
        StmtIr::MayThrow => marks_calls,
        StmtIr::Release { .. }
        | StmtIr::Handoff { .. }
        | StmtIr::Absent { .. }
        | StmtIr::MaybeAbsent { .. }
        | StmtIr::Escaped { .. }
        | StmtIr::ReturnsNil { .. }
        | StmtIr::Copy { .. }
        | StmtIr::Clobber { .. }
        | StmtIr::GoBeginReceiver { .. }
        | StmtIr::NonPool { .. }
        | StmtIr::Defer { .. }
        | StmtIr::Block { .. }
        | StmtIr::Branch { .. }
        | StmtIr::Loop { .. }
        | StmtIr::Try { .. }
        | StmtIr::Return => return None,
        _ if marks_calls => return None,
        _ => false,
    };
    let mut state = st.clone();
    state.deferred_mut().passed.clear();
    let held = state.held_mut();
    if marked {
        if mode.cancelled {
            // Only a handler raises a cancellation again. Another `raise` is an ordinary error.
            held.retain(|id, _| mode.settled.contains(id));
        }
        return Some(state);
    }
    let settled = held.keys().filter(|id| mode.settled.contains(id)).copied();
    if !mode.cancelled {
        mode.assumed.extend(settled);
    }
    held.retain(|id, _| !mode.settled.contains(id));
    if matches!(stmt, StmtIr::Undecided) {
        if !mode.cancelled {
            let points = held.keys().map(|&id| (id, BTreeSet::new()));
            mode.undecided.extend(points);
        }
        return None;
    }
    Some(state)
}
