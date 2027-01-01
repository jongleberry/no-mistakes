//! Cross-file parent -> child component matching with bounded prop forwarding.

mod bound;
mod env;
mod unresolved;

use super::match_pair::{
    check_action_pair, check_pair_with_args, resolve_handler_source, resolve_state,
};
use super::{Issue, IssueKind};
use crate::shared_pending_id::facts::{
    ActionCall, ChildUse, GuardKind, RowGuard, RowKey, UnitFacts, ValueSource,
};
use crate::shared_pending_id::link::Link;
use env::{build_env, env_get, resolve_prop_source, transition_locks, ResolvedProp};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use std::path::{Path, PathBuf};

const MAX_CHILD_DEPTH: usize = 3;

struct ChildCtx<'a, 'b> {
    link: &'b Link<'a>,
    caller_path: &'b Path,
    caller_unit: &'a UnitFacts,
    caller_env: &'b [(String, ResolvedProp<'a>)],
    caller_in_list: bool,
    keys: Vec<(String, RowKey)>,
    depth: usize,
}

pub(super) fn analyze_child_use<'a>(
    link: &Link<'a>,
    parent_path: &Path,
    parent_unit: &'a UnitFacts,
    child: &ChildUse,
    issues: &mut Vec<Issue>,
) {
    let ctx = ChildCtx {
        link,
        caller_path: parent_path,
        caller_unit: parent_unit,
        caller_env: &[],
        caller_in_list: false,
        keys: Vec::new(),
        depth: 0,
    };
    analyze_child_env(&ctx, child, issues);
}

fn analyze_child_env(ctx: &ChildCtx<'_, '_>, child: &ChildUse, issues: &mut Vec<Issue>) {
    if ctx.depth >= MAX_CHILD_DEPTH {
        unresolved::report_unresolved_child(ctx, child, issues);
        return;
    }
    let Some(((child_path, _), child_unit)) = ctx.link.resolve_unit(ctx.caller_path, &child.target)
    else {
        unresolved::report_unresolved_child(ctx, child, issues);
        return;
    };
    let in_list = ctx.caller_in_list || child.in_list;
    let env = build_env(ctx.caller_path, ctx.caller_unit, ctx.caller_env, child);
    let next_ctx = ChildCtx {
        link: ctx.link,
        caller_path: &child_path,
        caller_unit: child_unit,
        caller_env: &env,
        caller_in_list: in_list,
        keys: bound::project_keys(ctx, child),
        depth: ctx.depth + 1,
    };

    for cguard in &child_unit.guards {
        let mut unknown = None;
        let result = check_child_guard(&next_ctx, cguard, &mut unknown);
        let (file, line) = if ctx.link.is_selected(&child_path) {
            (child_path.clone(), cguard.line)
        } else {
            (ctx.caller_path.to_path_buf(), child.line)
        };
        let kind = match (result, unknown) {
            (Some((owner, release_line)), _) => IssueKind::SharedPendingId {
                release_file: relative_slash_path(ctx.link.root(), &owner),
                release_line,
                same_file: owner == file,
            },
            (_, Some(kind)) => kind,
            _ => continue,
        };
        issues.push(Issue { file, line, kind });
    }

    for nested in &child_unit.child_uses {
        analyze_child_env(&next_ctx, nested, issues);
    }
}

fn check_child_guard(
    ctx: &ChildCtx<'_, '_>,
    cguard: &RowGuard,
    unknown: &mut Option<IssueKind>,
) -> Option<(PathBuf, usize)> {
    cguard.action.as_ref()?;
    match &cguard.kind {
        GuardKind::EqRow { source, row_key } => {
            check_child_eq_row(ctx, cguard, source, row_key, unknown)
        }
        GuardKind::PropBool if ctx.caller_in_list => bound::check_bool(ctx, cguard, unknown),
        _ => None,
    }
}

fn check_child_eq_row(
    ctx: &ChildCtx<'_, '_>,
    cguard: &RowGuard,
    source: &ValueSource,
    row_key: &RowKey,
    unknown: &mut Option<IssueKind>,
) -> Option<(PathBuf, usize)> {
    if !matches!(source, ValueSource::Prop(_) | ValueSource::PropSlot { .. }) {
        return None;
    }
    if !cguard.in_list && !ctx.caller_in_list {
        return None;
    }
    let (s_file, s_unit, s_src) =
        resolve_prop_source(source, ctx.caller_path, ctx.caller_unit, ctx.caller_env)?;
    let (st, transitions) =
        unresolved::guard_state(ctx, cguard, &s_file, s_unit, &s_src, row_key, unknown)?;
    let Some(ActionCall::Ref {
        source: act_src,
        args,
    }) = &cguard.action
    else {
        return None;
    };
    if let ValueSource::Prop(name) = act_src {
        if let Some(prop @ ResolvedProp::Action { .. }) = env_get(ctx.caller_env, name) {
            let key = bound::project(&ctx.keys, row_key).unwrap_or(RowKey::Unknown);
            return bound::check(ctx, prop, &st, &key, &transitions, unknown);
        }
    }
    let (a_file, a_unit, a_src) =
        resolve_prop_source(act_src, ctx.caller_path, ctx.caller_unit, ctx.caller_env)?;
    let handler = resolve_handler_source(ctx.link, &a_file, a_unit, &a_src)?;
    // A child can invoke the same fixed action for every item in the map.
    let unresolved_key = !cguard.in_list
        && matches!(row_key, RowKey::Path(root, _) if root.starts_with("prop:"))
        && bound::project(&ctx.keys, row_key).is_none();
    let row_key = if unresolved_key {
        &RowKey::Unknown
    } else {
        row_key
    };
    *unknown = None;
    check_pair_with_args(ctx.link, &st, &handler, row_key, args, &transitions)?
        .map_err(|kind| *unknown = Some(kind))
        .ok()
        .map(|line| (handler.owner_file, line))
}
