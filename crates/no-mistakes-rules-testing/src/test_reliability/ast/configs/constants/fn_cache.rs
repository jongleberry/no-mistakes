use super::super::super::ConfigProperty;
use super::types::NestedArrays;
use no_mistakes_ts_facts::ast::property_key_name;
use oxc_ast::ast::ObjectPropertyKind;
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;
use rustc_hash::FxHashMap;
use std::cell::{Cell, OnceCell, RefCell};

#[derive(Clone, Copy)]
pub(in super::super) enum NamedFnBoundary {
    SingleCall(NodeId),
    Stop,
    Uncertain,
}

#[derive(Default)]
pub(in super::super::super) struct FnCache<'ast> {
    external_callback_fns: RefCell<FxHashMap<NodeId, bool>>,
    named_fn_boundaries: RefCell<FxHashMap<SymbolId, NamedFnBoundary>>,
    plain_object_symbols: RefCell<FxHashMap<SymbolId, bool>>,
    nested_arrays_by_expr: RefCell<FxHashMap<usize, NestedArrays>>,
    entries_props: RefCell<FxHashMap<(usize, usize), FxHashMap<String, ConfigProperty<'ast>>>>,
    pub(in super::super) plain_cjs_exports: OnceCell<bool>,
    pub(in super::super) import_meta_mutated: OnceCell<bool>,
    pub(in super::super::super) external_fn_ref_visits: Cell<usize>,
    pub(in super::super::super) assign_source_prop_visits: Cell<usize>,
    pub(in super::super::super) config_entry_prop_visits: Cell<usize>,
}

impl<'ast> FnCache<'ast> {
    pub(in super::super) fn lookup_entry_property(
        &self,
        entries: &'ast [ObjectPropertyKind<'ast>],
        name: &str,
    ) -> Option<ConfigProperty<'ast>> {
        let key = (entries.as_ptr().addr(), entries.len());
        if !self.entries_props.borrow().contains_key(&key) {
            let mut map = FxHashMap::default();
            for prop in entries {
                self.config_entry_prop_visits
                    .set(self.config_entry_prop_visits.get() + 1);
                match prop {
                    ObjectPropertyKind::ObjectProperty(p) => {
                        if let Some(k) = property_key_name(&p.key) {
                            map.insert(
                                k.into_owned(),
                                ConfigProperty {
                                    key_span: p.key.span(),
                                    value: Some(&p.value),
                                },
                            );
                        }
                    }
                    ObjectPropertyKind::MethodProperty(p) => {
                        if let Some(k) = property_key_name(&p.key) {
                            map.insert(
                                k.into_owned(),
                                ConfigProperty {
                                    key_span: p.key.span(),
                                    value: None,
                                },
                            );
                        }
                    }
                    ObjectPropertyKind::SpreadProperty(_) => {}
                }
            }
            self.entries_props.borrow_mut().insert(key, map);
        }
        self.entries_props
            .borrow()
            .get(&key)
            .and_then(|map| map.get(name).copied())
    }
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
