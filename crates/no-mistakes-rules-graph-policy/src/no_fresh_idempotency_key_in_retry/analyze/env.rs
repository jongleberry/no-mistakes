//! Retain source order so a later assignment cannot supply an earlier key.
use super::eval::eval_expr;
use super::flow::Freshness;
use crate::no_fresh_idempotency_key_in_retry::facts::{
    ExprFact, FnFacts, FnId, LocalBinding, SymId, WriteKind,
};
use crate::no_fresh_idempotency_key_in_retry::link::Link;
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};

#[derive(Default, Clone)]
pub(super) struct Env(
    FxHashMap<SymId, Vec<(u32, Freshness)>>,
    FxHashMap<SymId, Storage>,
);

#[derive(Clone)]
pub(super) enum Storage {
    Undefined,
    Null,
    Defined,
    Captured,
    Object(Vec<String>),
    Unknown,
}

impl Env {
    pub(super) fn bound(&self, symbol: SymId) -> bool {
        self.1.contains_key(&symbol)
    }
    pub(super) fn bind(&mut self, symbol: SymId, result: Freshness, storage: Storage) {
        self.set(symbol, 0, result);
        self.1.insert(symbol, storage);
    }

    pub(super) fn storage(&self, expr: &ExprFact) -> Storage {
        match expr {
            ExprFact::Undefined => Storage::Undefined,
            ExprFact::Null => Storage::Null,
            ExprFact::Defined | ExprFact::FnRef(_) => Storage::Defined,
            ExprFact::Object(props) => {
                Storage::Object(props.iter().map(|(name, _)| name.clone()).collect())
            }
            ExprFact::Binding {
                symbol,
                prop: None,
                captured,
                ..
            } => self.1.get(symbol).cloned().unwrap_or(if *captured {
                Storage::Captured
            } else {
                Storage::Unknown
            }),
            _ => Storage::Unknown,
        }
    }

    pub(super) fn lazy_field(&self, symbol: SymId, name: &str) -> WriteKind {
        match self.1.get(&symbol) {
            Some(Storage::Captured) => WriteKind::GuardedLazy,
            Some(Storage::Object(keys)) if !keys.iter().any(|key| key == name) => {
                WriteKind::Unconditional
            }
            _ => WriteKind::Conditional,
        }
    }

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
    for (&symbol, binding) in &func.locals {
        if matches!(binding, LocalBinding::Uninitialized) {
            env.1.insert(symbol, Storage::Undefined);
        }
    }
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
        let kind = if let WriteKind::Lazy(sym) = kind {
            match env.1.get(&sym) {
                Some(Storage::Undefined | Storage::Null) => WriteKind::Unconditional,
                Some(Storage::Defined | Storage::Object(_)) => continue,
                _ => WriteKind::Conditional,
            }
        } else {
            kind
        };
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
        let storage = if kind == WriteKind::Conditional {
            Storage::Unknown
        } else {
            env.storage(expr)
        };
        env.1.insert(symbol, storage);
        env.set(symbol, offset, value);
    }
}
