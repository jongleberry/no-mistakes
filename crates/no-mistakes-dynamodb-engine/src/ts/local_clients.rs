mod bind;
mod collect;
mod eval;
mod evidence;
mod flow_ir;
mod fn_body;
mod guards;
mod helpers;
mod ir;
mod resolve;
mod types;

pub(in crate::ts) use guards::extract_client_guard_in_class;
pub(in crate::ts) use helpers::{
    is_absence_literal, is_direct_client_init, is_global_id, is_global_undefined,
    is_sdk_client_class, static_member_key, unwrap_keep_non_null,
};

use super::imports::TsDynamoImports;
use oxc_ast::ast::{IdentifierReference, Program};
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(in crate::ts) enum ClientValue {
    #[default]
    Unrelated,
    Unproven,
    MaybeClient,
    Client,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(in crate::ts) struct ClientSlot {
    pub(in crate::ts) state: ClientValue,
    pub(in crate::ts) promised: bool,
    pub(in crate::ts) wrapper: Option<String>,
    pub(in crate::ts) binding: Option<u32>,
}

include!("local_clients/slot.rs");

#[derive(Clone, Debug)]
pub(super) struct ResolvedObject {
    pub(super) static_props: FxHashMap<String, ClientSlot>,
    pub(super) static_non_client: FxHashSet<String>,
    pub(super) homogeneous: bool,
    pub(super) homogeneous_wrapper: Option<String>,
    pub(super) homogeneous_promised: bool,
    pub(super) has_dynamic_writes: bool,
    pub(super) has_any_client: bool,
}

#[derive(Clone, Debug)]
pub(super) enum ResolvedBinding {
    Client(ClientSlot),
    Factory {
        wrapper: Option<String>,
        promised: bool,
    },
    PassThroughFactory {
        param_indices: Vec<usize>,
        rest_from: Option<usize>,
    },
    Map {
        wrapper: Option<String>,
        promised: bool,
    },
    Object(ResolvedObject),
    Class(u32),
    ClassInstance(u32),
    UnprovenFactory,
    UnprovenMap,
    UnprovenObject,
    Unrelated,
}

pub(in crate::ts) struct LocalClientIndex {
    pub(in crate::ts) bindings: Arc<FxHashMap<u32, u32>>,
    resolved: FxHashMap<u32, ResolvedBinding>,
    captured_mutated: FxHashSet<u32>,
    monotonic_client_vars: FxHashSet<u32>,
    pub(super) reassigned: FxHashSet<u32>,
    pub(super) redeclared: FxHashSet<u32>,
    class_fields: FxHashMap<(u32, bool, String), ClientSlot>,
    class_methods: FxHashMap<(u32, bool, String), ResolvedBinding>,
    evidenced_client_bindings: FxHashSet<u32>,
    evidenced_client_factories: FxHashSet<u32>,
    typed_client_arrays: FxHashSet<u32>,
    cast_client_spans: FxHashSet<u32>,
    pub(super) has_eval_or_with: bool,
    pub(super) value_writes: super::value_writes::ValueWrites,
}

impl LocalClientIndex {
    pub(in crate::ts) fn collect(
        program: &Program<'_>,
        imports: &TsDynamoImports,
        bindings: Arc<FxHashMap<u32, u32>>,
    ) -> Self {
        let state = collect::collect_candidates(program, imports, &bindings);
        let value_writes = super::value_writes::collect(program, &bindings);
        resolve::resolve_all(state, imports, bindings, value_writes)
    }

    pub(super) fn resolve_ref(&self, id: &IdentifierReference<'_>) -> Option<&ResolvedBinding> {
        let bid = self.bindings.get(&id.span.start)?;
        self.resolved.get(bid)
    }

    pub(super) fn resolve_by_bid(&self, bid: u32) -> Option<&ResolvedBinding> {
        self.resolved.get(&bid)
    }

    pub(in crate::ts) fn binding_id(&self, start: u32) -> u32 {
        self.bindings.get(&start).copied().unwrap_or(start)
    }

    pub(in crate::ts) fn is_captured_mutated(&self, binding: u32) -> bool {
        self.has_eval_or_with
            || (self.captured_mutated.contains(&binding)
                && !self.monotonic_client_vars.contains(&binding))
    }
    pub(in crate::ts) fn class_field_slot(
        &self,
        class_span: u32,
        is_static: bool,
        name: &str,
    ) -> Option<ClientSlot> {
        self.class_fields
            .get(&(class_span, is_static, name.to_owned()))
            .cloned()
    }
    pub(in crate::ts) fn class_method_binding(
        &self,
        class_span: u32,
        is_static: bool,
        name: &str,
    ) -> Option<&ResolvedBinding> {
        self.class_methods
            .get(&(class_span, is_static, name.to_owned()))
    }

    pub(in crate::ts) fn resolved_client_slot(&self, binding: u32) -> Option<ClientSlot> {
        match self.resolved.get(&binding) {
            Some(ResolvedBinding::Client(slot)) if slot.state != ClientValue::Unrelated => {
                Some(slot.clone().with_binding(binding))
            }
            _ => None,
        }
    }

    pub(super) fn is_evidenced_client_binding(&self, id: &IdentifierReference<'_>) -> bool {
        self.bindings
            .get(&id.span.start)
            .is_some_and(|b| self.evidenced_client_bindings.contains(b))
    }

    pub(super) fn is_evidenced_client_factory(&self, id: &IdentifierReference<'_>) -> bool {
        self.bindings
            .get(&id.span.start)
            .is_some_and(|b| self.evidenced_client_factories.contains(b))
    }

    pub(super) fn is_typed_client_array(&self, id: &IdentifierReference<'_>) -> bool {
        self.bindings
            .get(&id.span.start)
            .is_some_and(|b| self.typed_client_arrays.contains(b))
    }

    pub(super) fn is_cast_client(&self, mut expr: &oxc_ast::ast::Expression<'_>) -> bool {
        use oxc_ast::ast::Expression;
        for _ in 0..8 {
            match expr {
                Expression::ParenthesizedExpression(p) => expr = &p.expression,
                Expression::TSNonNullExpression(n) => expr = &n.expression,
                Expression::TSAsExpression(a) => {
                    if self.cast_client_spans.contains(&a.span.start) {
                        return true;
                    }
                    expr = &a.expression;
                }
                Expression::TSSatisfiesExpression(s) => {
                    if self.cast_client_spans.contains(&s.span.start) {
                        return true;
                    }
                    expr = &s.expression;
                }
                Expression::TSTypeAssertion(t) => {
                    if self.cast_client_spans.contains(&t.span.start) {
                        return true;
                    }
                    expr = &t.expression;
                }
                _ => break,
            }
        }
        false
    }
}
