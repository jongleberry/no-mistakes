//! Call and callback-argument freshness evaluation.

use super::env::Env;
use super::eval::{alternatives, eval_expr, evaluate, producer_label};
use super::flow::{Freshness, MAX_DEPTH};
use crate::no_fresh_idempotency_key_in_retry::facts::{ExprFact, FnId, Target};
use crate::no_fresh_idempotency_key_in_retry::link::Link;
use no_mistakes_core::fx::FxHashSet;
use std::path::{Path, PathBuf};

pub(super) struct CallArgs<'a> {
    pub(super) callee: &'a Target,
    pub(super) args: &'a [ExprFact],
    pub(super) spread: Option<usize>,
    pub(super) line: usize,
}

pub(super) fn eval_call(
    link: &Link<'_>,
    file: &Path,
    call: CallArgs<'_>,
    env: &Env,
    depth: usize,
    nesting: usize,
    active: &mut FxHashSet<(PathBuf, FnId)>,
) -> Freshness {
    if let Some(producer) = link.match_producer(file, call.callee) {
        return Freshness::Fresh {
            producer_label: producer_label(producer),
            producer_file: file.to_path_buf(),
            producer_line: call.line,
        };
    }
    let Some((path, id)) = link.resolve_fn(file, call.callee) else {
        if link.uncertain_producer(file, call.callee)
            || call
                .args
                .iter()
                .map(|part| evaluate(link, file, part, env, depth, nesting + 1, active))
                .any(|v| !matches!(v, Freshness::Stable))
        {
            return Freshness::Ambiguous {
                reason: "cannot trace the producer through this call".into(),
            };
        }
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
    if active.contains(&(path.clone(), id)) {
        return Freshness::Ambiguous {
            reason: "recursive helper return".into(),
        };
    }
    let inner = super::params::bind(
        link,
        (file, env),
        (&path, func),
        (call.args, call.spread),
        depth,
        active,
    );
    // Return values see the same closure effects as a direct sink.
    let inner = super::flow::analyze_fn(
        link,
        None,
        (&path, id),
        inner,
        depth + 1,
        active,
        &mut Vec::new(),
    );
    active.insert((path.clone(), id));
    let value = alternatives(
        func.returns
            .iter()
            .map(|ret| eval_expr(link, &path, ret, &inner, depth + 1, active)),
    );
    active.remove(&(path, id));
    value
}

pub(super) struct CallbackArg<'a> {
    pub(super) callee: &'a Target,
    pub(super) value: &'a ExprFact,
    pub(super) line: usize,
}

pub(super) fn eval_callback_arg(
    link: &Link<'_>,
    file: &Path,
    arg: CallbackArg<'_>,
    env: &Env,
    depth: usize,
    nesting: usize,
    active: &mut FxHashSet<(PathBuf, FnId)>,
) -> Freshness {
    let is_callable = matches!(arg.callee, Target::Immediate(_))
        || link.match_producer(file, arg.callee).is_some()
        || link.resolve_fn(file, arg.callee).is_some();
    if is_callable {
        let unknown = [
            ExprFact::Unknown,
            ExprFact::Unknown,
            ExprFact::Unknown,
            ExprFact::Unknown,
        ];
        eval_call(
            link,
            file,
            CallArgs {
                callee: arg.callee,
                args: &unknown,
                spread: None,
                line: arg.line,
            },
            env,
            depth,
            nesting,
            active,
        )
    } else {
        evaluate(link, file, arg.value, env, depth, nesting, active)
    }
}
