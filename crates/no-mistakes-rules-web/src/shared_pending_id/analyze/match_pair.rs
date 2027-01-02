//! State/handler resolution and global-lock predicates.

pub(super) mod keys;
use super::IssueKind;
use crate::shared_pending_id::facts::{
    ActionCall, HandlerFact, RowGuard, RowKey, StateFact, UnitFacts, ValueSource,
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
    transitions: &[usize],
) -> Option<Result<(PathBuf, usize), IssueKind>> {
    match action {
        ActionCall::Unknown => None,
        ActionCall::Inline { handler } => {
            let resolved = ResolvedHandler {
                calls: vec![],
                owner_file: file.to_path_buf(),
                owner_unit: unit,
                handler,
            };
            check_pair_with_args(link, st, &resolved, row_key, &[], transitions)
                .map(|result| result.map(|line| (resolved.owner_file, line)))
        }
        ActionCall::Ref { source, args } => {
            let resolved = resolve_handler_source(link, file, unit, source)?;
            check_pair_with_args(link, st, &resolved, row_key, args, transitions)
                .map(|result| result.map(|line| (resolved.owner_file, line)))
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
        .any(|lock| collect_lock(link, file, unit, lock, st, &mut Vec::new()))
}

// Only the sequence of hook calls owning the guarded state can lock its writes.
pub(super) fn collect_lock(
    link: &Link<'_>,
    file: &Path,
    unit: &UnitFacts,
    source: &ValueSource,
    st: &ResolvedState<'_>,
    transitions: &mut Vec<usize>,
) -> bool {
    let mut pending = vec![(file.to_path_buf(), unit, source, 0)];
    while let Some((path, owner, value, depth)) = pending.pop() {
        match value {
            ValueSource::GlobalBusyOf(locks) => {
                pending.extend(locks.iter().map(|v| (path.clone(), owner, v, depth)));
            }
            ValueSource::HookSlot { call_id, slot } => {
                let Some((expected, name, id)) = st.calls.get(depth) else {
                    continue;
                };
                if expected != &path || name != &owner.name || id != call_id {
                    continue;
                }
                let Some(call) = owner.hook_calls.get(*call_id) else {
                    continue;
                };
                let Some(((next, _), hook)) = link.resolve_unit(&path, &call.target) else {
                    continue;
                };
                if let Some(ret) = hook.returns.iter().find(|r| &r.key == slot) {
                    pending.push((next, hook, &ret.value, depth + 1));
                }
            }
            _ if depth != st.calls.len() || !std::ptr::eq(owner, st.owner_unit) => {}
            ValueSource::LocalState(id) if *id == st.state.id => return true,
            ValueSource::TransitionPending(id) => transitions.push(*id),
            _ => {}
        }
    }
    false
}

pub(super) fn check_pair_with_args(
    link: &Link<'_>,
    st: &ResolvedState<'_>,
    handler: &ResolvedHandler<'_>,
    row_key: &RowKey,
    args: &[Option<RowKey>],
    transitions: &[usize],
) -> Option<Result<usize, IssueKind>> {
    if is_quiet_state(st.state)
        || !std::ptr::eq(handler.owner_unit, st.owner_unit)
        || handler.calls != st.calls
    {
        return None;
    }
    let h = handler.handler;
    let release = keys::release_line(link, &handler.owner_file, h, st.state.id, transitions)?;
    let set = h.sets.iter().find(|s| s.state_id == st.state.id)?;
    let matches = if let Some((index, path)) = &set.param_path {
        args.get(*index)
            .and_then(Option::as_ref)
            .map(|arg| compose_matches(arg, path, row_key))
    } else {
        set.row_key.as_ref().map(|key| key == row_key)
    };
    match matches {
        Some(true) => Some(Ok(release)),
        Some(false) if matches!(row_key, RowKey::Literal(_)) => None,
        _ => Some(Err(IssueKind::UnanalyzableKey)),
    }
}
