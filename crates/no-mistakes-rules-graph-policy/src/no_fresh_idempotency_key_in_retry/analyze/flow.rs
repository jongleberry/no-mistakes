//! Freshness propagation through locals, aliases, helpers, and immediate callbacks.

use super::env::{populate_env, Env};
use super::eval::{check_escapes, eval_expr};
use super::keys::check_key_writes;
use super::{Issue, IssueKind};
use crate::no_fresh_idempotency_key_in_retry::facts::{ArgFact, FnId};
use crate::no_fresh_idempotency_key_in_retry::link::Link;
use no_mistakes_core::fx::FxHashSet;
use std::path::{Path, PathBuf};

pub(super) const MAX_DEPTH: usize = 4;

pub(super) struct RetryContext<'a> {
    pub(super) retry_file: &'a Path,
    pub(super) retry_line: usize,
    pub(super) retry_label: &'a str,
}

#[derive(Clone, Debug)]
pub(super) enum Freshness {
    Fresh {
        producer_label: String,
        producer_file: PathBuf,
        producer_line: usize,
    },
    Stable,
    Ambiguous {
        reason: String,
    },
}

pub(super) fn analyze_fn(
    link: &Link<'_>,
    ctx: &RetryContext<'_>,
    target: (&Path, FnId),
    incoming_env: &Env,
    depth: usize,
    active: &mut FxHashSet<(PathBuf, FnId)>,
    issues: &mut Vec<Issue>,
) {
    let (file, fn_id) = target;
    if depth > MAX_DEPTH {
        issues.push(Issue {
            file: ctx.retry_file.to_path_buf(),
            line: ctx.retry_line,
            kind: IssueKind::UnanalyzableDepth,
        });
        return;
    }
    if !active.insert((file.to_path_buf(), fn_id)) {
        return;
    }
    let Some(func) = link
        .file(file)
        .and_then(|file_facts| file_facts.functions.get(fn_id))
    else {
        active.remove(&(file.to_path_buf(), fn_id));
        return;
    };
    let mut env = incoming_env.clone();
    populate_env(link, file, func, depth, active, &mut env);
    check_key_writes(link, ctx, file, func, &env, depth, issues);
    check_escapes(link, ctx, file, func, issues);

    for call in &func.calls {
        for &cb_id in &call.immediate_callbacks {
            analyze_fn(link, ctx, (file, cb_id), &env, depth + 1, active, issues);
        }
        let Some((callee_file, callee_id)) = link.resolve_fn(file, &call.callee) else {
            continue;
        };
        let Some(callee) = link
            .file(&callee_file)
            .and_then(|file_facts| file_facts.functions.get(callee_id))
        else {
            continue;
        };
        let mut callee_env = if file == callee_file {
            env.clone()
        } else {
            Env::default()
        };
        let mut spread = false;
        for (idx, param) in callee.params.iter().enumerate() {
            spread |= matches!(call.args.get(idx), Some(ArgFact::Spread(_)));
            let Some(sym) = param else { continue };
            let value = match call.args.get(idx) {
                Some(ArgFact::Expr(expr) | ArgFact::Spread(expr)) => {
                    eval_expr(link, file, expr, &env, depth, active)
                }
                _ => Freshness::Stable,
            };
            callee_env.set(
                *sym,
                0,
                if spread {
                    value.uncertain("spread arguments can change parameter positions")
                } else {
                    value
                },
            );
        }
        analyze_fn(
            link,
            ctx,
            (&callee_file, callee_id),
            &callee_env,
            depth + 1,
            active,
            issues,
        );
    }
    active.remove(&(file.to_path_buf(), fn_id));
}

impl Freshness {
    pub(super) fn uncertain(self, reason: &str) -> Self {
        match self {
            Self::Fresh { .. } => Self::Ambiguous {
                reason: reason.into(),
            },
            other => other,
        }
    }
}
