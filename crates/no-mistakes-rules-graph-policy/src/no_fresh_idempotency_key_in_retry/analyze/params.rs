//! Both helper calls and helper return evaluation use the same argument binding.
use super::env::{Env, Storage};
use super::eval::eval_expr;
use super::flow::Freshness;
use crate::no_fresh_idempotency_key_in_retry::facts::{ArgFact, ExprFact, FnFacts, FnId};
use crate::no_fresh_idempotency_key_in_retry::link::Link;
use no_mistakes_core::fx::FxHashSet;
use std::path::{Path, PathBuf};

impl ArgFact {
    pub(super) fn value(&self) -> ExprFact {
        match self {
            Self::Expr(expr) | Self::Spread(expr) => expr.clone(),
            Self::Callback(id) => ExprFact::FnRef(*id),
            _ => ExprFact::Unknown,
        }
    }
}

pub(super) fn bind(
    link: &Link<'_>,
    caller: (&Path, &Env),
    target: (&Path, &FnFacts),
    arguments: (&[ExprFact], Option<usize>),
    depth: usize,
    active: &mut FxHashSet<(PathBuf, FnId)>,
) -> Env {
    let (file, env) = caller;
    let (path, func) = target;
    let (args, spread) = arguments;
    let mut inner = if file == path {
        env.for_call()
    } else {
        Env::default()
    };
    inner.select_defaults(func, Some((args, spread)));
    for param in &func.params {
        let sym = param.symbol;
        if spread.is_some_and(|start| param.index >= start) {
            inner.bind(
                sym,
                Freshness::Ambiguous {
                    reason: "spread arguments can change parameter positions".into(),
                },
                Storage::Unknown,
            );
            continue;
        }
        let arg = args.get(param.index).unwrap_or(&ExprFact::Undefined);
        let sources = param.projection.project(arg);
        let mut storage = Storage::Unknown;
        let result = super::eval::alternatives(sources.iter().map(|&(value, defaulted)| {
            let (source, scope, level) = if defaulted {
                (path, &inner, depth + 1)
            } else {
                (file, env, depth)
            };
            let value = param.value(value);
            if sources.len() == 1 {
                storage = scope.storage(&value);
            }
            eval_expr(link, source, &value, scope, level, active)
        }));
        inner.bind(sym, result, storage);
    }
    inner
}

pub(super) fn bind_unknown(
    link: &Link<'_>,
    file: &Path,
    func: &FnFacts,
    depth: usize,
    active: &mut FxHashSet<(PathBuf, FnId)>,
    env: &mut Env,
) {
    if env.defaults.is_empty() {
        env.select_defaults(func, None);
    }
    for param in &func.params {
        if env.bound(param.symbol) {
            continue;
        }
        let result = super::eval::alternatives(
            param
                .projection
                .project(&ExprFact::Unknown)
                .into_iter()
                .map(|(value, _)| eval_expr(link, file, &param.value(value), env, depth, active)),
        );
        env.bind(param.symbol, result, Storage::Unknown);
    }
}
