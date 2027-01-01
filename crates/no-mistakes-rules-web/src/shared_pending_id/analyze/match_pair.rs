//! State/handler resolution and global-lock predicates.

use crate::shared_pending_id::facts::{
    ActionCall, ClearKind, HandlerFact, RowGuard, RowKey, StateFact, UnitFacts, ValueSource,
};
use crate::shared_pending_id::link::Link;
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub(super) struct ResolvedState<'a> {
    pub(super) owner_file: PathBuf,
    pub(super) owner_unit: &'a UnitFacts,
    pub(super) state: &'a StateFact,
}

#[derive(Clone)]
pub(super) struct ResolvedHandler<'a> {
    pub(super) owner_file: PathBuf,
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
    match source {
        ValueSource::LocalState(id) => Some(ResolvedState {
            owner_file: file.to_path_buf(),
            owner_unit: unit,
            state: unit.states.get(*id)?,
        }),
        ValueSource::HookSlot { call_id, slot } => {
            let call = unit.hook_calls.get(*call_id)?;
            let ((hook_file, _), hook_unit) = link.resolve_unit(file, &call.target)?;
            let ret = hook_unit.returns.iter().find(|r| &r.key == slot)?;
            resolve_state(link, &hook_file, hook_unit, &ret.value)
        }
        _ => None,
    }
}

pub(super) fn resolve_handler_source<'a>(
    link: &Link<'a>,
    file: &Path,
    unit: &'a UnitFacts,
    source: &ValueSource,
) -> Option<ResolvedHandler<'a>> {
    match source {
        ValueSource::LocalHandler(id) => Some(ResolvedHandler {
            owner_file: file.to_path_buf(),
            handler: unit.handlers.get(*id)?,
        }),
        ValueSource::HookSlot { call_id, slot } => {
            let call = unit.hook_calls.get(*call_id)?;
            let ((hook_file, _), hook_unit) = link.resolve_unit(file, &call.target)?;
            let ret = hook_unit.returns.iter().find(|r| &r.key == slot)?;
            resolve_handler_source(link, &hook_file, hook_unit, &ret.value)
        }
        _ => None,
    }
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
                owner_file: file.to_path_buf(),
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
        ValueSource::GlobalBusyOf(inner) => resolve_state(link, file, unit, inner)
            .is_some_and(|ls| ls.owner_file == st.owner_file && ls.state.id == st.state.id),
        ValueSource::HookSlot { call_id, slot } => {
            let Some(call) = unit.hook_calls.get(*call_id) else {
                return false;
            };
            let Some(((hook_file, _), hook_unit)) = link.resolve_unit(file, &call.target) else {
                return false;
            };
            let Some(ret) = hook_unit.returns.iter().find(|r| &r.key == slot) else {
                return false;
            };
            lock_matches_state(link, &hook_file, hook_unit, &ret.value, st)
        }
        other => resolve_state(link, file, unit, other)
            .is_some_and(|ls| ls.owner_file == st.owner_file && ls.state.id == st.state.id),
    }
}

pub(super) fn check_pair_with_args(
    link: &Link<'_>,
    st: &ResolvedState<'_>,
    handler: &ResolvedHandler<'_>,
    row_key: &RowKey,
    args: &[Option<RowKey>],
) -> Option<usize> {
    if is_quiet_state(st.state) || handler.owner_file != st.owner_file {
        return None;
    }
    let h = handler.handler;
    if !h.has_awaited_write || h.is_latest_only_read {
        return None;
    }
    if !h.awaited_helpers.is_empty()
        && h.awaited_helpers
            .iter()
            .all(|target| link.is_read_only_helper(&handler.owner_file, target))
    {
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
        if s.state_id != st.state.id || s.is_clear || s.is_bool {
            return false;
        }
        if let Some((param_idx, prop_path)) = &s.param_path {
            if let Some(Some(arg_key)) = args.get(*param_idx) {
                return compose_matches(arg_key, prop_path, row_key);
            }
        }
        s.row_key.as_ref().is_some_and(|rk| rk == row_key)
    });
    if !sets_this_row {
        return None;
    }
    match h.clear_by_state.iter().find(|(sid, _)| *sid == st.state.id) {
        Some((_, ClearKind::Unconditional { line })) => Some(*line),
        _ => None,
    }
}

fn compose_matches(arg_key: &RowKey, prop_path: &[String], guard_key: &RowKey) -> bool {
    match (arg_key, guard_key) {
        (RowKey::Path(a_root, a_props), RowKey::Path(g_root, g_props)) => {
            if a_root != g_root {
                return false;
            }
            let mut combined = a_props.clone();
            combined.extend(prop_path.iter().cloned());
            &combined == g_props
        }
        (RowKey::Literal(a), RowKey::Literal(g)) => prop_path.is_empty() && a == g,
        _ => false,
    }
}
