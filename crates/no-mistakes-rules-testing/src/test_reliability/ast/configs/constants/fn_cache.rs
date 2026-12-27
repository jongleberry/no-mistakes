use super::super::super::ConfigProperty;
use super::super::choices::Choices;
use super::types::NestedArrays;
pub(in super::super) use super::types::{NamedFnBoundary, ObjectExprSafety};
use oxc_semantic::{NodeId, SymbolId};
use rustc_hash::FxHashMap;
use std::cell::{Cell, OnceCell, RefCell};

mod object;

fn bump(cell: &Cell<usize>) {
    cell.set(cell.get() + 1);
}

#[derive(Default)]
pub(in super::super::super) struct FnCache<'ast> {
    external_callback_fns: RefCell<FxHashMap<NodeId, bool>>,
    named_fn_boundaries: RefCell<FxHashMap<SymbolId, NamedFnBoundary>>,
    plain_object_symbols: RefCell<FxHashMap<SymbolId, bool>>,
    safe_member_read_symbols: RefCell<FxHashMap<SymbolId, bool>>,
    object_expr_safety: RefCell<FxHashMap<usize, ObjectExprSafety>>,
    object_assign_calls: RefCell<FxHashMap<usize, bool>>,
    nested_arrays_by_expr: RefCell<FxHashMap<usize, NestedArrays>>,
    entries_props: RefCell<FxHashMap<(usize, usize), FxHashMap<String, ConfigProperty<'ast>>>>,
    enclosing_choices: RefCell<FxHashMap<NodeId, Choices<'ast>>>,
    decl_writes: RefCell<FxHashMap<NodeId, (bool, bool)>>,
    pub(in super::super) plain_cjs_exports: OnceCell<bool>,
    pub(in super::super) import_meta_mutated: OnceCell<bool>,
    pub(in super::super::super) external_fn_ref_visits: Cell<usize>,
    pub(in super::super::super) assign_source_prop_visits: Cell<usize>,
    pub(in super::super::super) assign_call_arg_visits: Cell<usize>,
    pub(in super::super::super) alias_binding_visits: Cell<usize>,
    pub(in super::super::super) named_fn_boundary_resolutions: Cell<usize>,
    pub(in super::super::super) config_entry_prop_visits: Cell<usize>,
    pub(in super::super::super) call_guard_ancestor_steps: Cell<usize>,
}

impl<'ast> FnCache<'ast> {
    pub(in super::super) fn get_enclosing_choices(
        &self,
        call_node: NodeId,
    ) -> Option<Choices<'ast>> {
        self.enclosing_choices.borrow().get(&call_node).cloned()
    }

    pub(in super::super) fn insert_enclosing_choices(
        &self,
        call_node: NodeId,
        choices: Choices<'ast>,
    ) {
        self.enclosing_choices
            .borrow_mut()
            .insert(call_node, choices);
    }

    pub(in super::super) fn record_call_guard_ancestor_step(&self) {
        bump(&self.call_guard_ancestor_steps);
    }

    pub(in super::super) fn has_decl_writes(&self, decl_id: NodeId) -> bool {
        self.decl_writes.borrow().contains_key(&decl_id)
    }

    pub(in super::super) fn get_decl_writes(&self, decl_id: NodeId) -> (bool, bool) {
        self.decl_writes
            .borrow()
            .get(&decl_id)
            .copied()
            .unwrap_or((false, false))
    }

    pub(in super::super) fn insert_decl_writes(&self, decl_id: NodeId, flags: (bool, bool)) {
        self.decl_writes.borrow_mut().insert(decl_id, flags);
    }

    pub(in super::super) fn cached_external_callback_fn(
        &self,
        fn_id: NodeId,
        compute: impl FnOnce() -> bool,
    ) -> bool {
        Self::cached_flag(&self.external_callback_fns, fn_id, compute)
    }

    pub(in super::super) fn record_external_fn_ref_visit(&self) {
        bump(&self.external_fn_ref_visits);
    }

    fn cached_flag<K: Copy + Eq + std::hash::Hash>(
        map: &RefCell<FxHashMap<K, bool>>,
        key: K,
        compute: impl FnOnce() -> bool,
    ) -> bool {
        if let Some(&cached) = map.borrow().get(&key) {
            return cached;
        }
        let value = compute();
        map.borrow_mut().insert(key, value);
        value
    }

    pub(in super::super) fn cached_plain_object_symbol(
        &self,
        sym: SymbolId,
        compute: impl FnOnce() -> bool,
    ) -> bool {
        Self::cached_flag(&self.plain_object_symbols, sym, compute)
    }

    pub(in super::super) fn cached_safe_member_read_symbol(
        &self,
        sym: SymbolId,
        compute: impl FnOnce() -> bool,
    ) -> bool {
        Self::cached_flag(&self.safe_member_read_symbols, sym, compute)
    }

    pub(in super::super) fn record_assign_source_prop_visit(&self) {
        bump(&self.assign_source_prop_visits);
    }

    pub(in super::super) fn cached_object_assign_call(
        &self,
        call_addr: usize,
        compute: impl FnOnce() -> bool,
    ) -> bool {
        Self::cached_flag(&self.object_assign_calls, call_addr, compute)
    }

    pub(in super::super) fn record_assign_call_arg_visit(&self) {
        bump(&self.assign_call_arg_visits);
    }

    pub(in super::super) fn record_alias_binding_visit(&self) {
        bump(&self.alias_binding_visits);
    }

    pub(in super::super) fn record_named_fn_boundary_resolution(&self) {
        bump(&self.named_fn_boundary_resolutions);
    }

    pub(in super::super) fn check_nested_array_expr(
        &self,
        expr_addr: usize,
        build: impl FnOnce() -> NestedArrays,
        check: impl FnOnce(&NestedArrays) -> bool,
    ) -> bool {
        let mut map = self.nested_arrays_by_expr.borrow_mut();
        check(map.entry(expr_addr).or_insert_with(build))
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
