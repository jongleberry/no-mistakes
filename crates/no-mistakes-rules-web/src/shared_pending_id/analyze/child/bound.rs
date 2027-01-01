//! Express child guard keys in the scope where a row callback captured its arguments.
use super::super::match_pair::ResolvedState;
use super::{check_action_pair, resolve_handler_source, ActionCall, ChildCtx, ChildUse, IssueKind};
use super::{env_get, unresolved, ResolvedProp, RowGuard, ValueSource};
use crate::shared_pending_id::facts::RowKey;
use std::path::PathBuf;

pub(super) fn project(keys: &[(String, RowKey)], key: &RowKey) -> Option<RowKey> {
    let RowKey::Path(root, path) = key else {
        return None;
    };
    let prop = root.strip_prefix("prop:")?;
    let (_, RowKey::Path(base, prefix)) = keys.iter().find(|(name, _)| name == prop)? else {
        return None;
    };
    let mut props = prefix.clone();
    props.extend_from_slice(path);
    Some(RowKey::Path(base.clone(), props))
}

pub(super) fn project_keys(ctx: &ChildCtx<'_, '_>, child: &ChildUse) -> Vec<(String, RowKey)> {
    child
        .keys
        .iter()
        .filter_map(|(name, key)| {
            let value = match key {
                RowKey::Path(root, _) if root.starts_with("prop:") => project(&ctx.keys, key)?,
                _ => key.clone(),
            };
            Some((name.clone(), value))
        })
        .collect()
}

pub(super) fn check(
    ctx: &ChildCtx<'_, '_>,
    prop: &ResolvedProp<'_>,
    st: &ResolvedState<'_>,
    key: &RowKey,
    transitions: &[usize],
    unknown: &mut Option<IssueKind>,
) -> Option<(PathBuf, usize)> {
    let ResolvedProp::Action {
        owner_file: file,
        owner_unit: unit,
        action,
    } = prop
    else {
        return None;
    };
    match action {
        ActionCall::Unknown => return None,
        ActionCall::Ref { source, .. } => {
            resolve_handler_source(ctx.link, file, unit, source)?;
        }
        ActionCall::Inline { .. } => {}
    }
    *unknown = None;
    match check_action_pair(ctx.link, file, unit, st, key, action, transitions)? {
        Ok(result) => Some(result),
        Err(kind) => {
            *unknown = Some(kind);
            None
        }
    }
}

pub(super) fn check_bool(
    ctx: &ChildCtx<'_, '_>,
    cguard: &RowGuard,
    unknown: &mut Option<IssueKind>,
) -> Option<(PathBuf, usize)> {
    for (name, prop) in ctx.caller_env {
        if !cguard
            .global_locked_sources
            .contains(&ValueSource::Prop(name.clone()))
        {
            continue;
        }
        let ResolvedProp::EqRow {
            owner_file,
            owner_unit,
            source,
            row_key,
            ..
        } = prop
        else {
            continue;
        };
        let mut candidate = None;
        let result = unresolved::guard_state(
            ctx,
            cguard,
            owner_file,
            owner_unit,
            source,
            row_key,
            &mut candidate,
        )
        .and_then(|(st, transitions)| {
            let ActionCall::Ref {
                source: ValueSource::Prop(action),
                ..
            } = cguard.action.as_ref()?
            else {
                return None;
            };
            check(
                ctx,
                env_get(ctx.caller_env, action)?,
                &st,
                row_key,
                &transitions,
                &mut candidate,
            )
        });
        if result.is_some() {
            return result;
        }
        if candidate.is_some() {
            *unknown = candidate;
        }
    }
    None
}
