use super::super::{bindings::Runner, Collector};
use super::combinations::Configs;
use super::unread::Unread;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, IdentifierReference};
use oxc_semantic::SymbolId;
use rustc_hash::FxHashMap;
use std::cell::RefCell;

#[derive(Clone, Default)]
pub(super) struct SymbolWrites<'ast> {
    pub(super) any_write: bool,
    pub(super) alias_mutated: bool,
    pub(super) direct_writes: Vec<(u32, &'ast str)>,
}

pub(super) enum ConstWrites<'ast> {
    None,
    Direct(Vec<&'ast str>),
    AliasedMutation,
}

/// Memoized config reads and per-symbol immutability/write summaries for one
/// file. Reusing them avoids exponential config walks and repeated reference
/// scans across conditions and repeated constant arguments.
#[derive(Default)]
pub(in super::super) struct ReadConstants<'ast> {
    configs: RefCell<FxHashMap<(usize, bool), Configs<'ast>>>,
    immutable_symbols: RefCell<FxHashMap<SymbolId, bool>>,
    symbol_writes: RefCell<FxHashMap<SymbolId, SymbolWrites<'ast>>>,
    #[cfg(test)]
    write_scans: std::cell::Cell<usize>,
}

impl<'ast> ReadConstants<'ast> {
    pub(super) fn cached_immutable(
        &self,
        symbol: SymbolId,
        compute: impl FnOnce() -> bool,
    ) -> bool {
        if let Some(&cached) = self.immutable_symbols.borrow().get(&symbol) {
            return cached;
        }
        let value = compute();
        self.immutable_symbols.borrow_mut().insert(symbol, value);
        value
    }

    pub(super) fn get_symbol_writes(&self, symbol: SymbolId) -> Option<SymbolWrites<'ast>> {
        self.symbol_writes.borrow().get(&symbol).cloned()
    }

    pub(super) fn insert_symbol_writes(&self, symbol: SymbolId, writes: SymbolWrites<'ast>) {
        self.symbol_writes.borrow_mut().insert(symbol, writes);
    }

    #[cfg(test)]
    pub(super) fn record_write_scan(&self) {
        self.write_scans.set(self.write_scans.get() + 1);
    }

    #[cfg(test)]
    pub(super) fn write_scans(&self) -> usize {
        self.write_scans.get()
    }
}

impl<'ast> Collector<'_, 'ast> {
    /// Every configuration that `expression` can evaluate to.
    pub(in super::super) fn configs(
        &self,
        expression: &'ast Expression<'ast>,
        runner: Runner,
    ) -> Configs<'ast> {
        if let Expression::Identifier(name) = unwrap_ts_wrappers(expression) {
            if let Some(configs) = self.constant_configs(name, runner) {
                return configs;
            }
        }
        self.read_configs(expression, runner)
    }

    /// The configurations of a `const`, if `name` stands for one.
    pub(super) fn constant_configs(
        &self,
        name: &IdentifierReference<'ast>,
        runner: Runner,
    ) -> Option<Configs<'ast>> {
        let value = self.bindings.constant_initializer(name)?;
        let configs = self.once(value, runner, Configs::unread(value), || {
            self.configs(value, runner)
        });
        Some(match self.const_writes(name) {
            ConstWrites::None => configs,
            ConstWrites::Direct(invalidated) => configs.changed(name.span, &invalidated),
            ConstWrites::AliasedMutation => Configs::unread_part(Unread::at(name.span)),
        })
    }

    /// Reads `source` once. `circle` stands for it where it is made from itself.
    pub(super) fn once<T>(
        &self,
        source: &'ast T,
        runner: Runner,
        circle: Configs<'ast>,
        read: impl FnOnce() -> Configs<'ast>,
    ) -> Configs<'ast> {
        let known = &self.read_constants.configs;
        let key = (std::ptr::from_ref(source).addr(), runner == Runner::Vitest);
        if let Some(known) = known.borrow().get(&key) {
            return known.clone();
        }
        known.borrow_mut().insert(key, circle);
        let configs = read();
        known.borrow_mut().insert(key, configs.clone());
        configs
    }

    /// The value of a `const`, or `expression` itself.
    pub(super) fn resolve_const(
        &self,
        expression: &'ast Expression<'ast>,
    ) -> &'ast Expression<'ast> {
        let mut value = expression;
        while let Expression::Identifier(name) = unwrap_ts_wrappers(value) {
            // An initializer names only what is declared before it, so this ends.
            let Some(initializer) = self.bindings.constant_initializer(name) else {
                break;
            };
            value = initializer;
        }
        value
    }
}
