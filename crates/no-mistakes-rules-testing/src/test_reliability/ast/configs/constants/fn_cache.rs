use super::types::NestedArrays;
use oxc_semantic::{NodeId, SymbolId};
use rustc_hash::FxHashMap;
use std::cell::{Cell, OnceCell, RefCell};

#[derive(Clone, Copy)]
pub(in super::super) enum NamedFnBoundary {
    SingleCall(NodeId),
    Stop,
    Uncertain,
}

#[derive(Default)]
pub(in super::super::super) struct FnCache {
    external_callback_fns: RefCell<FxHashMap<NodeId, bool>>,
    named_fn_boundaries: RefCell<FxHashMap<SymbolId, NamedFnBoundary>>,
    plain_object_symbols: RefCell<FxHashMap<SymbolId, bool>>,
    nested_arrays_by_expr: RefCell<FxHashMap<usize, NestedArrays>>,
    pub(in super::super) plain_cjs_exports: OnceCell<bool>,
    pub(in super::super) import_meta_mutated: OnceCell<bool>,
    pub(in super::super::super) external_fn_ref_visits: Cell<usize>,
    pub(in super::super::super) assign_source_prop_visits: Cell<usize>,
}

impl FnCache {
    pub(in super::super) fn cached_external_callback_fn(
        &self,
        fn_id: NodeId,
        compute: impl FnOnce() -> bool,
    ) -> bool {
        if let Some(&cached) = self.external_callback_fns.borrow().get(&fn_id) {
            return cached;
        }
        let value = compute();
        self.external_callback_fns.borrow_mut().insert(fn_id, value);
        value
    }

    pub(in super::super) fn record_external_fn_ref_visit(&self) {
        self.external_fn_ref_visits
            .set(self.external_fn_ref_visits.get() + 1);
    }

    pub(in super::super) fn cached_plain_object_symbol(
        &self,
        sym: SymbolId,
        compute: impl FnOnce() -> bool,
    ) -> bool {
        if let Some(&cached) = self.plain_object_symbols.borrow().get(&sym) {
            return cached;
        }
        let value = compute();
        self.plain_object_symbols.borrow_mut().insert(sym, value);
        value
    }

    pub(in super::super) fn record_assign_source_prop_visit(&self) {
        self.assign_source_prop_visits
            .set(self.assign_source_prop_visits.get() + 1);
    }

    pub(in super::super) fn check_nested_array_expr(
        &self,
        expr_addr: usize,
        build: impl FnOnce() -> NestedArrays,
        check: impl FnOnce(&NestedArrays) -> bool,
    ) -> bool {
        if !self.nested_arrays_by_expr.borrow().contains_key(&expr_addr) {
            let arrays = build();
            self.nested_arrays_by_expr
                .borrow_mut()
                .insert(expr_addr, arrays);
        }
        self.nested_arrays_by_expr
            .borrow()
            .get(&expr_addr)
            .is_some_and(check)
    }

    pub(in super::super) fn get_named_fn_boundary(&self, sym: SymbolId) -> Option<NamedFnBoundary> {
        self.named_fn_boundaries.borrow().get(&sym).copied()
    }

    pub(in super::super) fn insert_named_fn_boundary(
        &self,
        sym: SymbolId,
        boundary: NamedFnBoundary,
    ) {
        self.named_fn_boundaries.borrow_mut().insert(sym, boundary);
    }
}
