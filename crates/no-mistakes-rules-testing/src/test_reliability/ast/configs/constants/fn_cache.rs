use super::super::super::ConfigProperty;
use super::types::NestedArrays;
pub(in super::super) use super::types::{NamedFnBoundary, ObjectExprSafety};
use no_mistakes_ts_facts::ast::property_key_name;
use oxc_ast::ast::{ObjectExpression, ObjectMethodKind, ObjectPropertyKind};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;
use rustc_hash::FxHashMap;
use std::cell::{Cell, OnceCell, RefCell};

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
    pub(in super::super) plain_cjs_exports: OnceCell<bool>,
    pub(in super::super) import_meta_mutated: OnceCell<bool>,
    pub(in super::super::super) external_fn_ref_visits: Cell<usize>,
    pub(in super::super::super) assign_source_prop_visits: Cell<usize>,
    pub(in super::super::super) assign_call_arg_visits: Cell<usize>,
    pub(in super::super::super) alias_binding_visits: Cell<usize>,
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
        Self::cached_flag(&self.external_callback_fns, fn_id, compute)
    }

    pub(in super::super) fn record_external_fn_ref_visit(&self) {
        self.external_fn_ref_visits
            .set(self.external_fn_ref_visits.get() + 1);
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

    pub(in super::super) fn object_expr_safety(
        &self,
        obj: &ObjectExpression<'_>,
    ) -> ObjectExprSafety {
        let addr = std::ptr::from_ref(obj).addr();
        if let Some(&cached) = self.object_expr_safety.borrow().get(&addr) {
            return cached;
        }
        let (mut safe_wrapper, mut plain_literal) = (true, true);
        for entry in &obj.properties {
            self.record_assign_source_prop_visit();
            match entry {
                ObjectPropertyKind::ObjectProperty(prop) => match property_key_name(&prop.key) {
                    Some(k) if k == "__proto__" => {
                        (safe_wrapper, plain_literal) = (false, false);
                        break;
                    }
                    Some(_) => {}
                    None => plain_literal = false,
                },
                ObjectPropertyKind::MethodProperty(m) => {
                    plain_literal = false;
                    if m.kind != ObjectMethodKind::Method {
                        safe_wrapper = false;
                        break;
                    }
                }
                ObjectPropertyKind::SpreadProperty(_) => plain_literal = false,
            }
        }
        let safety = ObjectExprSafety {
            safe_wrapper,
            plain_literal,
        };
        self.object_expr_safety.borrow_mut().insert(addr, safety);
        safety
    }

    pub(in super::super) fn record_assign_source_prop_visit(&self) {
        self.assign_source_prop_visits
            .set(self.assign_source_prop_visits.get() + 1);
    }

    pub(in super::super) fn cached_object_assign_call(
        &self,
        call_addr: usize,
        compute: impl FnOnce() -> bool,
    ) -> bool {
        Self::cached_flag(&self.object_assign_calls, call_addr, compute)
    }

    pub(in super::super) fn record_assign_call_arg_visit(&self) {
        self.assign_call_arg_visits
            .set(self.assign_call_arg_visits.get() + 1);
    }

    pub(in super::super) fn record_alias_binding_visit(&self) {
        self.alias_binding_visits
            .set(self.alias_binding_visits.get() + 1);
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
