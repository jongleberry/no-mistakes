//! Expression freshness evaluation and producer escape checks.

use super::env::{populate_env, Env};
use super::flow::{Freshness, RetryContext, MAX_DEPTH};
use super::{Issue, IssueKind};
use crate::no_fresh_idempotency_key_in_retry::facts::{ExprFact, FnFacts, FnId};
use crate::no_fresh_idempotency_key_in_retry::link::Link;
use crate::no_fresh_idempotency_key_in_retry::options::ProducerTarget;
use no_mistakes_core::fx::FxHashSet;
use std::path::{Path, PathBuf};

pub(super) fn eval_expr(
    link: &Link<'_>,
    file: &Path,
    expr: &ExprFact,
    env: &Env,
    depth: usize,
    active: &mut FxHashSet<(PathBuf, FnId)>,
) -> Freshness {
    evaluate(link, file, expr, env, depth, 0, active)
}

fn evaluate(
    link: &Link<'_>,
    file: &Path,
    expr: &ExprFact,
    env: &Env,
    depth: usize,
    nesting: usize,
    active: &mut FxHashSet<(PathBuf, FnId)>,
) -> Freshness {
    if nesting > 6 {
        return Freshness::Ambiguous {
            reason: "expression depth exceeds the analysis limit (6)".into(),
        };
    }
    let mut child = |part: &ExprFact| evaluate(link, file, part, env, depth, nesting + 1, active);
    match expr {
        ExprFact::Call {
            callee,
            line,
            args,
            spread,
        } => {
            if let Some(producer) = link.match_producer(file, callee) {
                return Freshness::Fresh {
                    producer_label: producer_label(producer),
                    producer_file: file.to_path_buf(),
                    producer_line: *line,
                };
            }
            let Some((path, id)) = link.resolve_fn(file, callee) else {
                return Freshness::Stable;
            };
            let Some(func) = link.file(&path).and_then(|facts| facts.functions.get(id)) else {
                return Freshness::Stable;
            };
            if depth >= MAX_DEPTH {
                return Freshness::Ambiguous {
                    reason: "helper depth exceeds the analysis limit (4)".into(),
                };
            }
            let mut inner = if file == path {
                env.clone()
            } else {
                Env::default()
            };
            for (index, param) in func.params.iter().enumerate() {
                let Some(sym) = param else { continue };
                let value = if spread.is_some_and(|start| index >= start) {
                    Freshness::Ambiguous {
                        reason: "spread arguments can change parameter positions".into(),
                    }
                } else {
                    args.get(index).map_or(Freshness::Stable, &mut child)
                };
                inner.set(*sym, 0, value);
            }
            if !active.insert((path.clone(), id)) {
                return Freshness::Ambiguous {
                    reason: "recursive helper return".into(),
                };
            }
            populate_env(link, &path, func, depth + 1, active, &mut inner);
            let value = alternatives(
                func.returns
                    .iter()
                    .map(|ret| eval_expr(link, &path, ret, &inner, depth + 1, active)),
            );
            active.remove(&(path, id));
            value
        }
        ExprFact::Binding {
            symbol,
            prop: None,
            offset,
        } => env.get(*symbol, *offset),
        ExprFact::Derived(parts) => parts
            .iter()
            .map(child)
            .find(|val| !matches!(val, Freshness::Stable))
            .unwrap_or(Freshness::Stable),
        ExprFact::Conditional(branches) => alternatives(branches.iter().map(child)),
        ExprFact::NullishFallback { primary, fallback } => match child(primary) {
            Freshness::Stable => child(fallback)
                .uncertain("fallback generates a fresh value when primary is nullish"),
            other => other,
        },
        _ => Freshness::Stable,
    }
}

fn alternatives(values: impl Iterator<Item = Freshness>) -> Freshness {
    let mut fresh = None;
    let mut stable = false;
    for value in values {
        match value {
            Freshness::Fresh { .. } => fresh = Some(value),
            Freshness::Ambiguous { .. } => return value,
            Freshness::Stable => stable = true,
        }
    }
    let value = fresh.unwrap_or(Freshness::Stable);
    if stable {
        value.uncertain("key may come from a fresh producer or an existing value")
    } else {
        value
    }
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
