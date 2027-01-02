//! Rest-array element and `arguments` freshness tracking for `Env` and parameter binding.
use super::env::{Env, Storage};
use super::eval::{alternatives, eval_expr};
use super::flow::Freshness;
use super::params::bind_projected;
use crate::no_fresh_idempotency_key_in_retry::facts::{ExprFact, FnId, Parameter, SymId};
use crate::no_fresh_idempotency_key_in_retry::link::Link;
use no_mistakes_core::fx::FxHashSet;
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub(super) enum ArgumentsEnv {
    Known(Vec<Freshness>),
    Spread {
        prefix: Vec<Freshness>,
        rest: Freshness,
    },
}

impl Env {
    pub(super) fn rest_element(&self, symbol: SymId, prop: &str) -> Option<Freshness> {
        let idx = prop.parse::<usize>().ok()?;
        let elems = self.rest_elements.get(&symbol)?;
        Some(elems.get(idx).cloned().unwrap_or(Freshness::Stable))
    }

    pub(super) fn argument(&self, index: usize) -> Freshness {
        match &self.arguments {
            Some(ArgumentsEnv::Known(vals)) => {
                vals.get(index).cloned().unwrap_or(Freshness::Stable)
            }
            Some(ArgumentsEnv::Spread { prefix, rest }) => {
                prefix.get(index).cloned().unwrap_or_else(|| rest.clone())
            }
            None => Freshness::Stable,
        }
    }

    pub(super) fn all_arguments(&self) -> Freshness {
        let iter: Vec<Freshness> = match &self.arguments {
            Some(ArgumentsEnv::Known(vals)) => vals.clone(),
            Some(ArgumentsEnv::Spread { prefix, rest }) => prefix
                .iter()
                .cloned()
                .chain(std::iter::once(rest.clone()))
                .collect(),
            None => return Freshness::Stable,
        };
        alternatives(iter.into_iter()).uncertain("cannot trace the selected property")
    }
}

pub(super) fn bind_rest(
    link: &Link<'_>,
    caller: (&Path, &Env),
    target: (&Path, &mut Env),
    param: &Parameter,
    arguments: (&[ExprFact], Option<usize>),
    depth: usize,
    active: &mut FxHashSet<(PathBuf, FnId)>,
) {
    let (file, env) = caller;
    let (path, inner) = target;
    let (args, spread) = arguments;
    let sym = param.symbol;
    if let Some(start) = spread {
        let value = if !param.projection.defaults.is_empty() {
            Freshness::Ambiguous {
                reason: "spread arguments can change parameter positions".into(),
            }
        } else {
            alternatives(
                args.get(start.min(param.index)..)
                    .unwrap_or(&[])
                    .iter()
                    .map(|arg| eval_expr(link, file, arg, env, depth, active)),
            )
            .uncertain("spread arguments can change parameter positions")
        };
        inner.bind(sym, value, Storage::Unknown);
    } else if param.projection.path.is_empty()
        && param.projection.defaults.is_empty()
        && param.rest_exclusions.is_none()
    {
        let elems: Vec<Freshness> = args
            .get(param.index..)
            .unwrap_or(&[])
            .iter()
            .map(|arg| eval_expr(link, file, arg, env, depth, active))
            .collect();
        let overall =
            alternatives(elems.iter().cloned()).uncertain("cannot trace the selected property");
        let keys = (0..elems.len()).map(|i| i.to_string()).collect();
        inner.bind(sym, overall, Storage::Object(keys));
        if !link
            .file(path)
            .is_some_and(|f| f.mutated_params.contains(&sym))
        {
            inner.bind_rest_elements(sym, elems);
        }
    } else {
        let rest_obj = super::projection::rest_args_object(args, param.index);
        bind_projected(
            link,
            (file, env),
            (path, inner),
            param,
            &rest_obj,
            depth,
            active,
        );
    }
}
