use super::super::combinations::Configs;
use super::types::{NestedArrays, PrimitiveMembers, SymbolWrites};
use oxc_semantic::SymbolId;
use rustc_hash::FxHashMap;
use std::cell::{Cell, OnceCell, RefCell};

/// Memoized config reads and per-symbol immutability/write summaries for one
/// file. Reusing them avoids exponential config walks and repeated reference
/// scans across conditions and repeated constant arguments.
#[derive(Default)]
pub(in super::super::super) struct ReadConstants<'ast> {
    pub(super) configs: RefCell<FxHashMap<(usize, bool, bool), Configs<'ast>>>,
    immutable_symbols: RefCell<FxHashMap<SymbolId, bool>>,
    symbol_writes: RefCell<FxHashMap<SymbolId, SymbolWrites<'ast>>>,
    primitive_members: RefCell<FxHashMap<SymbolId, PrimitiveMembers>>,
    nested_arrays: RefCell<FxHashMap<SymbolId, NestedArrays>>,
    destructured_members: RefCell<FxHashMap<usize, FxHashMap<SymbolId, String>>>,
    unmutated_string_arrays: RefCell<FxHashMap<SymbolId, bool>>,
    first_exit_in_body: RefCell<FxHashMap<(usize, u8), Option<u32>>>,
    pub(in super::super) include_post_writes: Cell<bool>,
    pub(in super::super::super) fn_cache: super::fn_cache::FnCache<'ast>,
    pub(in super::super) process_mutated: OnceCell<bool>,
    pub(in super::super) top_level_returns: OnceCell<Vec<u32>>,
    pub(in super::super) non_direct_cjs_exports: OnceCell<bool>,
    pub(in super::super::super) write_scans: Cell<usize>,
    pub(in super::super::super) return_scans: Cell<usize>,
    pub(in super::super::super) export_ref_scans: Cell<usize>,
    pub(in super::super::super) write_effects_applied: Cell<usize>,
    pub(in super::super::super) primitive_prop_visits: Cell<usize>,
    pub(in super::super::super) array_prop_visits: Cell<usize>,
    pub(in super::super::super) destructured_prop_visits: Cell<usize>,
    pub(in super::super::super) exit_stmt_visits: Cell<usize>,
}

impl<'ast> ReadConstants<'ast> {
    pub(in super::super) fn cached_immutable(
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

    pub(in super::super) fn has_symbol_writes(&self, symbol: SymbolId) -> bool {
        self.symbol_writes.borrow().contains_key(&symbol)
    }

    pub(in super::super) fn with_symbol_writes<R>(
        &self,
        symbol: SymbolId,
        f: impl FnOnce(Option<&SymbolWrites<'ast>>) -> R,
    ) -> R {
        f(self.symbol_writes.borrow().get(&symbol))
    }

    pub(in super::super) fn insert_symbol_writes(
        &self,
        symbol: SymbolId,
        writes: SymbolWrites<'ast>,
    ) {
        self.symbol_writes.borrow_mut().insert(symbol, writes);
    }

    pub(in super::super) fn record_write_scan(&self) {
        self.write_scans.set(self.write_scans.get() + 1);
    }

    pub(in super::super) fn record_write_effects(&self, count: usize) {
        self.write_effects_applied
            .set(self.write_effects_applied.get() + count);
    }

    pub(in super::super) fn check_primitive_member(
        &self,
        symbol: SymbolId,
        build: impl FnOnce() -> PrimitiveMembers,
        check: impl FnOnce(&PrimitiveMembers) -> bool,
    ) -> bool {
        if !self.primitive_members.borrow().contains_key(&symbol) {
            let members = build();
            self.primitive_members.borrow_mut().insert(symbol, members);
        }
        self.primitive_members
            .borrow()
            .get(&symbol)
            .is_some_and(check)
    }

    pub(in super::super) fn record_primitive_prop_visit(&self) {
        self.primitive_prop_visits
            .set(self.primitive_prop_visits.get() + 1);
    }

    pub(in super::super) fn check_nested_array(
        &self,
        symbol: SymbolId,
        build: impl FnOnce() -> NestedArrays,
        check: impl FnOnce(&NestedArrays) -> bool,
    ) -> bool {
        if !self.nested_arrays.borrow().contains_key(&symbol) {
            let arrays = build();
            self.nested_arrays.borrow_mut().insert(symbol, arrays);
        }
        self.nested_arrays.borrow().get(&symbol).is_some_and(check)
    }

    pub(in super::super) fn record_array_prop_visit(&self) {
        self.array_prop_visits.set(self.array_prop_visits.get() + 1);
    }

    pub(in super::super) fn lookup_destructured_member(
        &self,
        decl_addr: usize,
        symbol: SymbolId,
        build: impl FnOnce() -> FxHashMap<SymbolId, String>,
    ) -> Option<String> {
        if !self.destructured_members.borrow().contains_key(&decl_addr) {
            let entries = build();
            self.destructured_members
                .borrow_mut()
                .insert(decl_addr, entries);
        }
        self.destructured_members
            .borrow()
            .get(&decl_addr)
            .and_then(|map| map.get(&symbol).cloned())
    }

    pub(in super::super) fn record_destructured_prop_visit(&self) {
        self.destructured_prop_visits
            .set(self.destructured_prop_visits.get() + 1);
    }

    pub(in super::super) fn cached_unmutated_string_array(
        &self,
        symbol: SymbolId,
        compute: impl FnOnce() -> bool,
    ) -> bool {
        if let Some(&cached) = self.unmutated_string_arrays.borrow().get(&symbol) {
            return cached;
        }
        let value = compute();
        self.unmutated_string_arrays
            .borrow_mut()
            .insert(symbol, value);
        value
    }

    pub(in super::super) fn record_return_scan(&self) {
        self.return_scans.set(self.return_scans.get() + 1);
    }

    pub(in super::super) fn record_export_ref_scan(&self) {
        self.export_ref_scans.set(self.export_ref_scans.get() + 1);
    }

    pub(in super::super) fn cached_first_exit(
        &self,
        body_addr: usize,
        compute: impl FnOnce() -> Option<u32>,
    ) -> Option<u32> {
        let key = (body_addr, 0);
        if let Some(&cached) = self.first_exit_in_body.borrow().get(&key) {
            return cached;
        }
        let value = compute();
        self.first_exit_in_body.borrow_mut().insert(key, value);
        value
    }

    pub(in super::super) fn cached_stmt_exit(
        &self,
        stmt_addr: usize,
        tag: u8,
        compute: impl FnOnce() -> bool,
    ) -> bool {
        let key = (stmt_addr, tag);
        if let Some(&cached) = self.first_exit_in_body.borrow().get(&key) {
            return cached.is_some();
        }
        let value = compute();
        self.first_exit_in_body
            .borrow_mut()
            .insert(key, value.then_some(0));
        value
    }

    pub(in super::super) fn record_exit_stmt_visit(&self) {
        self.exit_stmt_visits.set(self.exit_stmt_visits.get() + 1);
    }
}
