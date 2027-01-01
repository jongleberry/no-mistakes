//! Expression freshness evaluation and producer escape checks.

use super::flow::{populate_env, Freshness, RetryContext, MAX_DEPTH};
use super::{Issue, IssueKind};
use crate::no_fresh_idempotency_key_in_retry::facts::{ExprFact, FnFacts, FnId, SymId};
use crate::no_fresh_idempotency_key_in_retry::link::Link;
use crate::no_fresh_idempotency_key_in_retry::options::ProducerTarget;
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};

pub(super) fn eval_expr(
    link: &Link<'_>,
    file: &Path,
    expr: &ExprFact,
    env: &FxHashMap<SymId, Freshness>,
    depth: usize,
    active: &mut FxHashSet<(PathBuf, FnId)>,
) -> Freshness {
    if depth > MAX_DEPTH + 2 {
        return Freshness::Stable;
    }
    match expr {
        ExprFact::Call { callee, line, .. } => {
            if let Some(producer) = link.match_producer(file, callee) {
                return Freshness::Fresh {
                    producer_label: producer_label(producer),
                    producer_file: file.to_path_buf(),
                    producer_line: *line,
                };
            }
            if let Some((callee_file, callee_id)) = link.resolve_fn(file, callee) {
                if active.insert((callee_file.clone(), callee_id)) {
                    let result =
                        eval_helper_return(link, &callee_file, callee_id, depth + 1, active);
                    active.remove(&(callee_file, callee_id));
                    return result;
                }
            }
            Freshness::Stable
        }
        ExprFact::Binding { symbol, prop: None } => {
            env.get(symbol).cloned().unwrap_or(Freshness::Stable)
        }
        ExprFact::Derived(parts) => {
            for part in parts {
                let val = eval_expr(link, file, part, env, depth + 1, active);
                if matches!(val, Freshness::Fresh { .. } | Freshness::Ambiguous { .. }) {
                    return val;
                }
            }
            Freshness::Stable
        }
        ExprFact::Conditional(branches) => {
            let mut saw_fresh = None;
            let mut saw_stable = false;
            for branch in branches {
                match eval_expr(link, file, branch, env, depth + 1, active) {
                    fresh @ Freshness::Fresh { .. } => saw_fresh = Some(fresh),
                    amb @ Freshness::Ambiguous { .. } => return amb,
                    Freshness::Stable => saw_stable = true,
                }
            }
            match (saw_fresh, saw_stable) {
                (Some(fresh), false) => fresh,
                (Some(_), true) => Freshness::Ambiguous {
                    reason: "key may come from a fresh producer or an existing value".into(),
                },
                (None, _) => Freshness::Stable,
            }
        }
        ExprFact::NullishFallback { primary, fallback } => {
            let first = eval_expr(link, file, primary, env, depth + 1, active);
            let second = eval_expr(link, file, fallback, env, depth + 1, active);
            match (first, second) {
                (fresh @ Freshness::Fresh { .. }, _) => fresh,
                (_, Freshness::Fresh { .. }) => Freshness::Ambiguous {
                    reason: "fallback generates a fresh value when primary is nullish".into(),
                },
                (amb @ Freshness::Ambiguous { .. }, _) | (_, amb @ Freshness::Ambiguous { .. }) => {
                    amb
                }
                _ => Freshness::Stable,
            }
        }
        _ => Freshness::Stable,
    }
}

fn eval_helper_return(
    link: &Link<'_>,
    file: &Path,
    fn_id: FnId,
    depth: usize,
    active: &mut FxHashSet<(PathBuf, FnId)>,
) -> Freshness {
    let Some(func) = link
        .file(file)
        .and_then(|file_facts| file_facts.functions.get(fn_id))
    else {
        return Freshness::Stable;
    };
    let mut env = FxHashMap::default();
    populate_env(link, file, func, depth, active, &mut env);
    for ret in &func.returns {
        let val = eval_expr(link, file, ret, &env, depth, active);
        if matches!(val, Freshness::Fresh { .. } | Freshness::Ambiguous { .. }) {
            return val;
        }
    }
    Freshness::Stable
}

pub(super) fn check_escapes(
    link: &Link<'_>,
    ctx: &RetryContext<'_>,
    file: &Path,
    func: &FnFacts,
    issues: &mut Vec<Issue>,
) {
    for esc in &func.producer_escapes {
        if let Some(producer) = link.match_producer(file, &esc.target) {
            issues.push(Issue {
                file: ctx.retry_file.to_path_buf(),
                line: if file == ctx.retry_file {
                    esc.line
                } else {
                    ctx.retry_line
                },
                kind: IssueKind::UnanalyzableProducerEscape {
                    producer_label: producer_label(producer),
                },
            });
        }
    }
}

fn producer_label(producer: &ProducerTarget) -> String {
    match producer {
        ProducerTarget::Global(name) => name.clone(),
        ProducerTarget::Module { module, export } => format!("{export} (from `{module}`)"),
    }
}
