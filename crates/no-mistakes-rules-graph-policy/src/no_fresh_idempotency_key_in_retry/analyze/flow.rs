//! Freshness propagation through locals, aliases, helpers, and immediate callbacks.

use super::eval::{check_escapes, eval_expr};
use super::keys::check_key_writes;
use super::{Issue, IssueKind};
use crate::no_fresh_idempotency_key_in_retry::facts::{
    ArgFact, ExprFact, FnFacts, FnId, LocalBinding, SymId, WriteKind,
};
use crate::no_fresh_idempotency_key_in_retry::link::Link;
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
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
    incoming_env: &FxHashMap<SymId, Freshness>,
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
    check_key_writes(link, ctx, file, func, &env, issues);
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
        let mut callee_env = FxHashMap::default();
        let mut any_fresh = false;
        for (idx, param_opt) in callee.params.iter().enumerate() {
            let Some(sym) = param_opt else {
                continue;
            };
            let val = match call.args.get(idx) {
                Some(ArgFact::Expr(expr)) => eval_expr(link, file, expr, &env, depth + 1, active),
                _ => Freshness::Stable,
            };
            if matches!(val, Freshness::Fresh { .. } | Freshness::Ambiguous { .. }) {
                any_fresh = true;
            }
            callee_env.insert(*sym, val);
        }
        if any_fresh || depth == 0 {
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
    }
    active.remove(&(file.to_path_buf(), fn_id));
}

pub(super) fn populate_env(
    link: &Link<'_>,
    file: &Path,
    func: &FnFacts,
    depth: usize,
    active: &mut FxHashSet<(PathBuf, FnId)>,
    env: &mut FxHashMap<SymId, Freshness>,
) {
    let mut expr_locals: Vec<(SymId, &ExprFact, bool)> = func
        .locals
        .iter()
        .filter_map(|(&sym, binding)| match binding {
            LocalBinding::Expr {
                expr, reassigned, ..
            } => Some((sym, expr, *reassigned)),
            _ => None,
        })
        .collect();
    expr_locals.sort_by_key(|(sym, _, _)| *sym);
    for _ in 0..expr_locals.len().clamp(1, 6) {
        for &(sym, expr, reassigned) in &expr_locals {
            let val = eval_expr(link, file, expr, env, depth, active);
            let final_val = match (reassigned, val) {
                (true, Freshness::Fresh { .. }) => Freshness::Ambiguous {
                    reason: "binding is reassigned inside the retry callback".into(),
                },
                (_, other) => other,
            };
            env.insert(sym, final_val);
        }
    }
    for write in &func.outer_writes {
        match write.kind {
            WriteKind::Unconditional => {
                let val = eval_expr(link, file, &write.value, env, depth, active);
                env.insert(write.symbol, val);
            }
            WriteKind::Conditional => {
                let val = eval_expr(link, file, &write.value, env, depth, active);
                if matches!(val, Freshness::Fresh { .. }) {
                    env.insert(
                        write.symbol,
                        Freshness::Ambiguous {
                            reason: "conditional reassignment of an outer binding inside retry"
                                .into(),
                        },
                    );
                }
            }
            WriteKind::GuardedLazy => {}
        }
    }
}
