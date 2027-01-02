//! Both helper calls and helper return evaluation use the same argument binding.
use super::arguments::{bind_rest, ArgumentsEnv};
use super::env::{Env, Storage};
use super::eval::{alternatives, eval_expr};
use super::flow::Freshness;
use crate::no_fresh_idempotency_key_in_retry::facts::{
    ArgFact, ExprFact, FnFacts, FnId, Parameter,
};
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
    if !func.is_arrow {
        if func.reads_arguments {
            let mut eval = |arg: &ExprFact| eval_expr(link, file, arg, env, depth, active);
            let arg_env = match (spread, func.mutated_arguments) {
                (None, false) => ArgumentsEnv::Known(args.iter().map(&mut eval).collect()),
                (None, true) => ArgumentsEnv::Spread {
                    prefix: Vec::new(),
                    rest: alternatives(args.iter().map(&mut eval))
                        .uncertain("cannot trace the selected property"),
                },
                (Some(start), mutated) => {
                    let split = if mutated { 0 } else { start };
                    let prefix = args[..split].iter().map(&mut eval).collect();
                    let rest = alternatives(args[split..].iter().map(&mut eval))
                        .uncertain("spread arguments can change parameter positions");
                    ArgumentsEnv::Spread { prefix, rest }
                }
            };
            inner.set_arguments(arg_env);
        } else {
            inner.arguments = None;
        }
    }
    for param in &func.params {
        let sym = param.symbol;
        if param.rest {
            bind_rest(
                link,
                (file, env),
                (path, &mut inner),
                param,
                (args, spread),
                depth,
                active,
            );
            continue;
        }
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
        bind_projected(
            link,
            (file, env),
            (path, &mut inner),
            param,
            arg,
            depth,
            active,
        );
    }
    inner
}

pub(super) fn bind_projected(
    link: &Link<'_>,
    caller: (&Path, &Env),
    target: (&Path, &mut Env),
    param: &Parameter,
    input: &ExprFact,
    depth: usize,
    active: &mut FxHashSet<(PathBuf, FnId)>,
) {
    let (file, env) = caller;
    let (path, inner) = target;
    let sources = param.projection.project(input);
    let mut storage = Storage::Unknown;
    let result = alternatives(sources.iter().map(|&(value, defaulted)| {
        let (source, scope, level) = if defaulted {
            (path, &*inner, depth + 1)
        } else {
            (file, env, depth)
        };
        let value = param.value(value);
        if sources.len() == 1 {
            storage = scope.storage(&value);
        }
        eval_expr(link, source, &value, scope, level, active)
    }));
    inner.bind(param.symbol, result, storage);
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
