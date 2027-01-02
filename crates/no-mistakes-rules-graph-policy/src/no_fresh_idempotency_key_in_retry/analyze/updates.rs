//! Apply declarations, assignments and effects at their execution offsets.
use super::env::{Env, Storage};
use super::eval::eval_expr;
use super::flow::Freshness;
use crate::no_fresh_idempotency_key_in_retry::facts::{
    CallFact, ExprFact, FnFacts, FnId, KeyWriteKind, LocalBinding, SymId, WriteKind,
};
use crate::no_fresh_idempotency_key_in_retry::link::Link;
use no_mistakes_core::fx::FxHashSet;
use std::path::{Path, PathBuf};

enum Update<'a> {
    Write(SymId, &'a ExprFact, WriteKind),
    Call(&'a CallFact),
    Field(SymId, &'a str),
}

pub(super) fn populate_env(
    link: &Link<'_>,
    file: &Path,
    func: &FnFacts,
    depth: usize,
    active: &mut FxHashSet<(PathBuf, FnId)>,
    env: &mut Env,
    mut on_call: impl FnMut(&CallFact, &mut Env, &mut FxHashSet<(PathBuf, FnId)>),
) {
    for (&symbol, binding) in &func.locals {
        if matches!(binding, LocalBinding::Uninitialized) {
            env.bind(symbol, Freshness::Stable, Storage::Undefined);
        }
    }
    let locals = func.locals.iter().filter_map(|(&symbol, binding)| {
        let LocalBinding::Expr { expr, offset, .. } = binding else {
            return None;
        };
        Some((
            *offset,
            Update::Write(symbol, expr, WriteKind::Unconditional),
        ))
    });
    let writes = func.outer_writes.iter().map(|write| {
        (
            write.offset,
            Update::Write(write.symbol, &write.value, write.kind),
        )
    });
    let calls = func
        .calls
        .iter()
        .map(|call| (call.offset, Update::Call(call)));
    let fields = func.key_writes.iter().filter_map(|write| {
        let (symbol, offset) = write.member?;
        let KeyWriteKind::Field(name) = &write.kind else {
            return None;
        };
        Some((offset, Update::Field(symbol, name)))
    });
    let mut updates: Vec<_> = calls.chain(locals).chain(writes).chain(fields).collect();
    updates.sort_by_key(|(offset, ..)| *offset);
    for (offset, update) in updates {
        let selection = env.selection(offset.saturating_sub(1));
        if selection == super::projection::Selection::Skipped {
            continue;
        }
        let (symbol, expr, kind) = match update {
            Update::Field(symbol, name) => {
                env.note_field(symbol, offset, name);
                continue;
            }
            Update::Call(call) => {
                on_call(call, env, active);
                continue;
            }
            Update::Write(symbol, expr, kind) => (symbol, expr, kind),
        };
        let kind = if let WriteKind::Lazy(test) = kind {
            env.lazy_scalar(symbol, offset, test)
        } else {
            kind
        };
        if kind == WriteKind::GuardedLazy {
            continue;
        }
        let value = eval_expr(link, file, expr, env, depth, active);
        env.assign(
            symbol,
            offset,
            value,
            env.storage(expr),
            kind == WriteKind::Conditional || selection == super::projection::Selection::Possible,
        );
    }
}
