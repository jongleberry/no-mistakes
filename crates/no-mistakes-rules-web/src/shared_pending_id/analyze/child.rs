//! Cross-file parent -> child component matching with bounded prop forwarding.

mod env;

use super::match_pair::{
    check_action_pair, check_pair_with_args, resolve_handler_source, resolve_state,
};
use super::{Issue, IssueKind};
use crate::shared_pending_id::facts::{
    ActionCall, ChildUse, GuardKind, RowGuard, UnitFacts, ValueSource,
};
use crate::shared_pending_id::link::Link;
use env::{build_env, env_get, env_globally_locks, resolve_prop_source, ResolvedProp};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use std::path::{Path, PathBuf};

const MAX_CHILD_DEPTH: usize = 3;

struct ChildCtx<'a, 'b> {
    link: &'b Link<'a>,
    caller_path: &'b Path,
    caller_unit: &'a UnitFacts,
    caller_env: &'b [(String, ResolvedProp<'a>)],
    caller_in_list: bool,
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
        depth: 0,
    };
    analyze_child_env(&ctx, child, issues);
}

fn analyze_child_env(ctx: &ChildCtx<'_, '_>, child: &ChildUse, issues: &mut Vec<Issue>) {
    if ctx.depth >= MAX_CHILD_DEPTH {
        return;
    }
    let Some(((child_path, _), child_unit)) = ctx.link.resolve_unit(ctx.caller_path, &child.target)
    else {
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
        depth: ctx.depth + 1,
    };

    for cguard in &child_unit.guards {
        if let Some((handler_owner, release_line)) = check_child_guard(&next_ctx, cguard) {
            let (report_file, report_line) = if ctx.link.is_selected(&child_path) {
                (child_path.clone(), cguard.line)
            } else {
                (ctx.caller_path.to_path_buf(), child.line)
            };
            issues.push(Issue {
                file: report_file.clone(),
                line: report_line,
                kind: IssueKind::SharedPendingId {
                    release_file: relative_slash_path(ctx.link.root(), &handler_owner),
                    release_line,
                    same_file: handler_owner == report_file,
                },
            });
        }
    }

    for nested in &child_unit.child_uses {
        analyze_child_env(&next_ctx, nested, issues);
    }
}

fn check_child_guard(ctx: &ChildCtx<'_, '_>, cguard: &RowGuard) -> Option<(PathBuf, usize)> {
    match &cguard.kind {
        GuardKind::EqRow { source, row_key } => check_child_eq_row(ctx, cguard, source, row_key),
        GuardKind::PropBool { prop } if ctx.caller_in_list => {
            check_child_prop_bool(ctx.link, ctx.caller_env, cguard, prop)
        }
        _ => None,
    }
}

fn check_child_eq_row(
    ctx: &ChildCtx<'_, '_>,
    cguard: &RowGuard,
    source: &ValueSource,
    row_key: &crate::shared_pending_id::facts::RowKey,
) -> Option<(PathBuf, usize)> {
    if !matches!(source, ValueSource::Prop(_) | ValueSource::PropSlot { .. }) {
        return None;
    }
    if !cguard.in_list && !ctx.caller_unit.has_list_iteration && !ctx.caller_in_list {
        return None;
    }
    let (s_file, s_unit, s_src) =
        resolve_prop_source(source, ctx.caller_path, ctx.caller_unit, ctx.caller_env)?;
    let st = resolve_state(ctx.link, &s_file, s_unit, &s_src)?;
    if env_globally_locks(ctx.link, ctx.caller_env, &st, cguard) {
        return None;
    }
    let Some(ActionCall::Ref {
        source: act_src,
        args,
    }) = &cguard.action
    else {
        return None;
    };
    let (a_file, a_unit, a_src) =
        resolve_prop_source(act_src, ctx.caller_path, ctx.caller_unit, ctx.caller_env)?;
    let handler = resolve_handler_source(ctx.link, &a_file, a_unit, &a_src)?;
    check_pair_with_args(ctx.link, &st, &handler, row_key, args)
        .map(|line| (handler.owner_file, line))
}

fn check_child_prop_bool(
    link: &Link<'_>,
    env: &[(String, ResolvedProp<'_>)],
    cguard: &RowGuard,
    guard_prop: &str,
) -> Option<(PathBuf, usize)> {
    let ResolvedProp::EqRow {
        owner_file,
        owner_unit,
        source,
        row_key,
    } = env_get(env, guard_prop)?.clone()
    else {
        return None;
    };
    let st = resolve_state(link, &owner_file, owner_unit, &source)?;
    if env_globally_locks(link, env, &st, cguard) {
        return None;
    }
    let Some(ActionCall::Ref {
        source: ValueSource::Prop(act_prop),
        ..
    }) = &cguard.action
    else {
        return None;
    };
    let (a_file, a_unit, action) = match env_get(env, act_prop)?.clone() {
        ResolvedProp::Action {
            owner_file: f,
            owner_unit: u,
            action,
        } => (f, u, action),
        ResolvedProp::Source {
            owner_file: f,
            owner_unit: u,
            source,
        } => (
            f,
            u,
            ActionCall::Ref {
                source,
                args: Vec::new(),
            },
        ),
        _ => return None,
    };
    check_action_pair(link, &a_file, a_unit, &st, &row_key, &action)
}
