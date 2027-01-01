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
use env::{build_env, env_globally_locks, resolve_prop_source, ResolvedProp};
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

    for cguard in &child_unit.guards {
        let hit = check_child_guard(ctx.link, &child_path, child_unit, &env, in_list, cguard);
        if let Some((handler_owner, release_line)) = hit {
            let (report_file, report_line) = if ctx.link.is_selected(&child_path) {
                (child_path.clone(), cguard.line)
            } else {
                (ctx.caller_path.to_path_buf(), child.line)
            };
            let same_file = handler_owner == report_file;
            let release_file = relative_slash_path(ctx.link.root(), &handler_owner);
            issues.push(Issue {
                file: report_file,
                line: report_line,
                kind: IssueKind::SharedPendingId {
                    release_file,
                    release_line,
                    same_file,
                },
            });
        }
    }

    let next_ctx = ChildCtx {
        link: ctx.link,
        caller_path: &child_path,
        caller_unit: child_unit,
        caller_env: &env,
        caller_in_list: in_list,
        depth: ctx.depth + 1,
    };
    for nested in &child_unit.child_uses {
        analyze_child_env(&next_ctx, nested, issues);
    }
}

fn check_child_guard<'a>(
    link: &Link<'a>,
    child_path: &Path,
    child_unit: &'a UnitFacts,
    env: &[(String, ResolvedProp<'a>)],
    in_list: bool,
    cguard: &RowGuard,
) -> Option<(PathBuf, usize)> {
    match &cguard.kind {
        GuardKind::EqRow { source, row_key } => {
            if !matches!(source, ValueSource::Prop(_) | ValueSource::PropSlot { .. }) {
                return None;
            }
            if !cguard.in_list && !child_unit.has_list_iteration && !in_list {
                return None;
            }
            let (s_file, s_unit, s_src) = resolve_prop_source(source, child_path, child_unit, env)?;
            let st = resolve_state(link, &s_file, s_unit, &s_src)?;
            if env_globally_locks(link, env, &st, cguard) {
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
                resolve_prop_source(act_src, child_path, child_unit, env)?;
            let handler = resolve_handler_source(link, &a_file, a_unit, &a_src)?;
            check_pair_with_args(link, &st, &handler, row_key, args)
                .map(|line| (handler.owner_file, line))
        }
        GuardKind::PropBool { prop: guard_prop } if in_list => {
            let Some(ResolvedProp::EqRow {
                owner_file,
                owner_unit,
                source,
                row_key,
            }) = env.iter().find(|(k, _)| k == guard_prop).map(|(_, v)| v)
            else {
                return None;
            };
            let st = resolve_state(link, owner_file, owner_unit, source)?;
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
            let (a_file, a_unit, action) = match env.iter().find(|(k, _)| k == act_prop)?.1.clone()
            {
                ResolvedProp::Action {
                    owner_file,
                    owner_unit,
                    action,
                } => (owner_file, owner_unit, action),
                ResolvedProp::Source {
                    owner_file,
                    owner_unit,
                    source,
                } => (
                    owner_file,
                    owner_unit,
                    ActionCall::Ref {
                        source,
                        args: Vec::new(),
                    },
                ),
                _ => return None,
            };
            check_action_pair(link, &a_file, a_unit, &st, row_key, &action)
        }
        _ => None,
    }
}
