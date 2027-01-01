//! State/handler resolution and global-lock predicates.

mod keys;
use crate::shared_pending_id::facts::{
    ActionCall, ClearKind, HandlerFact, RowGuard, RowKey, StateFact, UnitFacts, ValueSource,
};
use crate::shared_pending_id::link::Link;
use keys::compose_matches;
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub(super) struct ResolvedState<'a> {
    pub(super) calls: keys::CallPath,
    pub(super) owner_file: PathBuf,
    pub(super) owner_unit: &'a UnitFacts,
    pub(super) state: &'a StateFact,
}

#[derive(Clone)]
pub(super) struct ResolvedHandler<'a> {
    pub(super) calls: keys::CallPath,
    pub(super) owner_file: PathBuf,
    pub(super) owner_unit: &'a UnitFacts,
    pub(super) handler: &'a HandlerFact,
}

pub(super) fn is_quiet_state(state: &StateFact) -> bool {
    state.is_collection
        || state.used_as_collection
        || (state.is_bool_only && !state.has_non_bool_write)
}

pub(super) fn resolve_state<'a>(
    link: &Link<'a>,
    file: &Path,
    unit: &'a UnitFacts,
    source: &ValueSource,
) -> Option<ResolvedState<'a>> {
    let (owner_file, owner_unit, calls, ValueSource::LocalState(id)) =
        keys::binding(link, file, unit, source)?
    else {
        return None;
    };
    Some(ResolvedState {
        owner_file,
        owner_unit,
        calls,
        state: owner_unit.states.get(id)?,
    })
}

pub(super) fn resolve_handler_source<'a>(
    link: &Link<'a>,
    file: &Path,
    unit: &'a UnitFacts,
    source: &ValueSource,
) -> Option<ResolvedHandler<'a>> {
    let (owner_file, owner_unit, calls, ValueSource::LocalHandler(id)) =
        keys::binding(link, file, unit, source)?
    else {
        return None;
    };
    Some(ResolvedHandler {
        owner_file,
        owner_unit,
        calls,
        handler: owner_unit.handlers.get(id)?,
    })
}

pub(super) fn check_action_pair(
    link: &Link<'_>,
    file: &Path,
    unit: &UnitFacts,
    st: &ResolvedState<'_>,
    row_key: &RowKey,
    action: &ActionCall,
) -> Option<(PathBuf, usize)> {
    match action {
        ActionCall::Inline { handler } => {
            let resolved = ResolvedHandler {
                calls: vec![],
                owner_file: file.to_path_buf(),
                owner_unit: unit,
                handler,
            };
            check_pair_with_args(link, st, &resolved, row_key, &[])
                .map(|line| (resolved.owner_file, line))
        }
        ActionCall::Ref { source, args } => {
            let resolved = resolve_handler_source(link, file, unit, source)?;
            check_pair_with_args(link, st, &resolved, row_key, args)
                .map(|line| (resolved.owner_file, line))
        }
    }
}

pub(super) fn is_globally_locked(
    link: &Link<'_>,
    file: &Path,
    unit: &UnitFacts,
    guard: &RowGuard,
    st: &ResolvedState<'_>,
) -> bool {
    guard
        .global_locked_sources
        .iter()
        .any(|lock| lock_matches_state(link, file, unit, lock, st))
}

fn lock_matches_state(
    link: &Link<'_>,
    file: &Path,
    unit: &UnitFacts,
    lock: &ValueSource,
    st: &ResolvedState<'_>,
) -> bool {
    match lock {
        ValueSource::TransitionPending(_) => true,
        _ => resolve_state(link, file, unit, lock).is_some_and(|ls| ls.same_binding(st)),
    }
}

impl ResolvedState<'_> {
    pub(super) fn same_binding(&self, other: &Self) -> bool {
        std::ptr::eq(self.state, other.state) && self.calls == other.calls
    }
}

pub(super) fn check_pair_with_args(
    link: &Link<'_>,
    st: &ResolvedState<'_>,
    handler: &ResolvedHandler<'_>,
    row_key: &RowKey,
    args: &[Option<RowKey>],
) -> Option<usize> {
    if is_quiet_state(st.state)
        || !std::ptr::eq(handler.owner_unit, st.owner_unit)
        || handler.calls != st.calls
    {
        return None;
    }
    let h = handler.handler;
    let (_, ClearKind::Unconditional { line, await_count }) = h
        .clear_by_state
        .iter()
        .find(|(sid, _)| *sid == st.state.id)?
    else {
        return None;
    };
    if h.awaited_helpers.iter().take(*await_count).all(|target| {
        target
            .as_ref()
            .is_some_and(|t| link.is_read_only_helper(&handler.owner_file, t))
    }) {
        return None;
    }
    if h.global_guard_states.contains(&st.state.id) {
        return None;
    }
    if let Some(tid) = h.wrapped_transition {
        if h.global_guard_transitions.contains(&tid) {
            return None;
        }
    }
    let sets_this_row = h.sets.iter().any(|s| {
        if s.state_id != st.state.id {
            return false;
        }
        if let Some((param_idx, prop_path)) = &s.param_path {
            return args
                .get(*param_idx)
                .and_then(Option::as_ref)
                .is_some_and(|arg| compose_matches(arg, prop_path, row_key));
        }
        s.row_key.as_ref().is_some_and(|rk| rk == row_key)
    });
    sets_this_row.then_some(*line)
}
