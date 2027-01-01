//! Retain source order so a later assignment cannot supply an earlier key.
use super::eval::eval_expr;
use super::flow::Freshness;
use crate::no_fresh_idempotency_key_in_retry::facts::{
    FnFacts, FnId, LocalBinding, SymId, WriteKind,
};
use crate::no_fresh_idempotency_key_in_retry::link::Link;
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};

#[derive(Default, Clone)]
pub(super) struct Env(FxHashMap<SymId, Vec<(u32, Freshness)>>);

impl Env {
    pub(super) fn get(&self, symbol: SymId, offset: u32) -> Freshness {
        self.0
            .get(&symbol)
            .and_then(|writes| writes.iter().rev().find(|(at, _)| *at <= offset))
            .map_or(Freshness::Stable, |(_, value)| value.clone())
    }

    pub(super) fn set(&mut self, symbol: SymId, offset: u32, value: Freshness) {
        self.0.entry(symbol).or_default().push((offset, value));
    }
}

pub(super) fn populate_env(
    link: &Link<'_>,
    file: &Path,
    func: &FnFacts,
    depth: usize,
    active: &mut FxHashSet<(PathBuf, FnId)>,
    env: &mut Env,
) {
    let locals = func.locals.iter().filter_map(|(&symbol, binding)| {
        let LocalBinding::Expr { expr, offset, .. } = binding else {
            return None;
        };
        Some((*offset, symbol, expr, WriteKind::Unconditional))
    });
    let writes = func
        .outer_writes
        .iter()
        .map(|write| (write.offset, write.symbol, &write.value, write.kind));
    let mut updates: Vec<_> = locals.chain(writes).collect();
    updates.sort_by_key(|(offset, ..)| *offset);
    for (offset, symbol, expr, kind) in updates {
        if kind == WriteKind::GuardedLazy {
            continue;
        }
        let mut value = eval_expr(link, file, expr, env, depth, active);
        if kind == WriteKind::Conditional {
            if matches!(value, Freshness::Stable) {
                value = env.get(symbol, offset);
            }
            value = value.uncertain("conditional assignment may retain an existing key");
        }
        env.set(symbol, offset, value);
    }
}
