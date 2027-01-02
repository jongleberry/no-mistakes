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
            Self::Object(props) => {
                ExprFact::Object(props.iter().map(|(k, v)| (k.clone(), v.value())).collect())
            }
            Self::Callback(id) => ExprFact::FnRef(*id),
            _ => ExprFact::Unknown,
        }
    }
}

pub(super) fn bind(
    link: &Link<'_>,
    caller: (&Path, &Env),
    callee: (&Path, &FnFacts),
    arguments: (&[ExprFact], Option<usize>),
    depth: usize,
    active: &mut FxHashSet<(PathBuf, FnId)>,
) -> Env {
    let (file, env) = caller;
    let (path, func) = callee;
    let (args, spread) = arguments;
    let mut inner = if file == path {
        env.clone()
    } else {
        Env::default()
    };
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
        let container = if matches!(arg, ExprFact::Undefined) {
            param.container_default.as_ref()
        } else {
            None
        };
        let value = container
            .unwrap_or(arg)
            .project(&param.path)
            .unwrap_or(&ExprFact::Unknown);
        let (source, scope, level) = if container.is_some() {
            (path, &inner, depth + 1)
        } else {
            (file, env, depth)
        };
        let mut storage = scope.storage(value);
        let mut result = eval_expr(link, source, value, scope, level, active);
        if let Some(default) = &param.default {
            if matches!(storage, Storage::Undefined) {
                result = eval_expr(link, path, default, &inner, depth + 1, active);
                storage = inner.storage(default);
            } else if !matches!(
                storage,
                Storage::Defined | Storage::Object(_) | Storage::Null
            ) && !matches!(result, Freshness::Fresh { .. })
            {
                let fallback = eval_expr(link, path, default, &inner, depth + 1, active);
                if !matches!(fallback, Freshness::Stable) {
                    result = fallback.uncertain("the argument may select a fresh default");
                }
                storage = Storage::Unknown;
            }
        }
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
    for param in &func.params {
        if env.bound(param.symbol) {
            continue;
        }
        let result = param.default.as_ref().map_or(Freshness::Stable, |expr| {
            eval_expr(link, file, expr, env, depth, active)
                .uncertain("the callback may receive an argument instead of using the default")
        });
        env.bind(param.symbol, result, Storage::Unknown);
    }
}
