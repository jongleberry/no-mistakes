//! What an `except` or `catch` handler starts with: the held checkouts and the error types that
//! their errors already went past.
use super::super::model::Handler;
use super::control::{FlowState, Mode};
use std::collections::{BTreeMap, BTreeSet};

/// Adds the state before the `try` to what its errors carry. It is no error of its own, so it holds
/// only what an error or an enclosing handler holds, and takes the types that errors went past.
pub(super) fn with_entry<S: FlowState>(st: &S, errors: Option<S>, settled: &BTreeSet<usize>) -> S {
    let mut entry = st.clone();
    let Some(mut errors) = errors else {
        return entry;
    };
    let held = errors.held_mut();
    let carried = |id: &usize| held.contains_key(id) || settled.contains(id);
    entry.held_mut().retain(|id, _| carried(id));
    entry.deferred_mut().passed = errors.deferred_mut().passed.clone();
    S::join_states(entry, errors)
}

/// Notes the types that would have stopped an error at one of these handlers, for the error in
/// `raised` and for one that may have left the body at an undecided point.
pub(super) fn go_past<S: FlowState>(
    raised: Option<&mut S>,
    undecided: BTreeMap<usize, BTreeSet<String>>,
    handlers: &[Handler],
    mode: &mut Mode,
) {
    let whole = handlers.iter().filter(|handler| !handler.filtered);
    let types = whole.flat_map(|h| h.types.iter().flatten()).cloned();
    let types: BTreeSet<_> = types.collect();
    if let Some(state) = raised {
        let held: Vec<_> = state.held_mut().keys().copied().collect();
        for id in held {
            let passed = state.deferred_mut().passed.entry(id).or_default();
            passed.extend(types.iter().cloned());
        }
    }
    for (id, mut passed) in undecided {
        passed.extend(types.iter().cloned());
        let points = mode.undecided.entry(id);
        points
            .and_modify(|known| known.retain(|name| passed.contains(name)))
            .or_insert(passed);
    }
}

/// Drops the checkouts that no error of the handler's types carries. An inner handler for the same
/// types took such an error. Other types may be related, so there a checkout counts only when a
/// statement of the `try` body itself left it held.
pub(super) fn enter<S: FlowState>(state: &mut S, handler: &Handler, seen: &BTreeSet<usize>) {
    let passed = std::mem::take(&mut state.deferred_mut().passed);
    if handler.types.is_none() {
        return;
    }
    state.held_mut().retain(|id, _| match passed.get(id) {
        Some(taken) if !taken.is_empty() => seen.contains(id) && !handler.is_covered_by(taken),
        _ => true,
    });
}
