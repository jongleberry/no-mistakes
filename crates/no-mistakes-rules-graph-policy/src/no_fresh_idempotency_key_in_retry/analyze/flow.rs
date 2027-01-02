//! Freshness propagation through locals, aliases, helpers, and immediate callbacks.

use super::env::Env;
use super::eval::check_escapes;
use super::keys::check_key_writes;
use super::updates::populate_env;
use super::{Issue, IssueKind};
use crate::no_fresh_idempotency_key_in_retry::facts::{ArgFact, FnId};
use crate::no_fresh_idempotency_key_in_retry::link::Link;
use no_mistakes_core::fx::FxHashSet;
use std::path::{Path, PathBuf};

pub(super) const MAX_DEPTH: usize = 4;

pub(super) struct RetryContext<'a> {
    pub(super) conditional: bool,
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
    ctx: Option<&RetryContext<'_>>,
    target: (&Path, FnId),
    mut env: Env,
    depth: usize,
    active: &mut FxHashSet<(PathBuf, FnId)>,
    issues: &mut Vec<Issue>,
) -> Env {
    let (file, fn_id) = target;
    if depth > MAX_DEPTH {
        if let Some(ctx) = ctx {
            issues.push(Issue {
                file: ctx.retry_file.to_path_buf(),
                line: ctx.retry_line,
                kind: IssueKind::UnanalyzableDepth,
            });
        }
        return env;
    }
    if !active.insert((file.to_path_buf(), fn_id)) {
        return env;
    }
    let Some(func) = link
        .file(file)
        .and_then(|file_facts| file_facts.functions.get(fn_id))
    else {
        active.remove(&(file.to_path_buf(), fn_id));
        return env;
    };
    // A retry implementation or array method may supply callback arguments.
    // No call-site argument list is known for these entries.
    super::params::bind_unknown(link, file, func, depth, active, &mut env);
    populate_env(
        link,
        file,
        func,
        depth,
        active,
        &mut env,
        |call, env, active| {
            let conditional = call.conditional
                || env.selection(call.offset - 1) == super::projection::Selection::Possible;
            let nested = ctx.map(|ctx| RetryContext {
                conditional: ctx.conditional || conditional,
                ..*ctx
            });
            for callback in &call.immediate_callbacks {
                let Some((path, cb_id)) = link.resolve_fn(file, callback) else {
                    continue;
                };
                let mut scope = if path == file {
                    env.for_call()
                } else {
                    Env::default()
                };
                if link
                    .file(&path)
                    .and_then(|file_facts| file_facts.functions.get(cb_id))
                    .is_some_and(|cb| !cb.is_arrow)
                {
                    scope.arguments = None;
                }
                let child = analyze_fn(
                    link,
                    nested.as_ref(),
                    (&path, cb_id),
                    scope,
                    depth + 1,
                    active,
                    issues,
                );
                // A scheduled callback need not run before the next statement.
                if path == file {
                    env.apply_call(child, call, true);
                }
            }
            let Some((callee_file, callee_id)) = link.resolve_fn(file, &call.callee) else {
                return;
            };
            let Some(callee) = link
                .file(&callee_file)
                .and_then(|file_facts| file_facts.functions.get(callee_id))
            else {
                return;
            };
            let args: Vec<_> = call.args.iter().map(ArgFact::value).collect();
            let spread = call
                .args
                .iter()
                .position(|arg| matches!(arg, ArgFact::Spread(_)));
            let callee_env = super::params::bind(
                link,
                (file, env),
                (&callee_file, callee),
                (&args, spread),
                depth,
                active,
            );
            let child = analyze_fn(
                link,
                nested.as_ref(),
                (&callee_file, callee_id),
                callee_env,
                depth + 1,
                active,
                issues,
            );
            if file == callee_file {
                env.apply_call(child, call, conditional);
            }
        },
    );
    if let Some(ctx) = ctx {
        check_key_writes(link, ctx, file, func, &env, depth, issues);
        check_escapes(link, ctx, file, func, issues);
    }
    active.remove(&(file.to_path_buf(), fn_id));
    env
}

impl Freshness {
    // Every part contributes, so a definite producer outweighs an uncertain part.
    pub(super) fn derived(parts: impl Iterator<Item = Self>) -> Self {
        let mut ambiguous = None;
        for part in parts {
            match part {
                Self::Fresh { .. } => return part,
                Self::Ambiguous { .. } => {
                    ambiguous.get_or_insert(part);
                }
                Self::Stable => {}
            }
        }
        ambiguous.unwrap_or(Self::Stable)
    }

    pub(super) fn uncertain(self, reason: &str) -> Self {
        match self {
            Self::Fresh { .. } => Self::Ambiguous {
                reason: reason.into(),
            },
            other => other,
        }
    }
}
