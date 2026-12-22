mod bind;
mod collect;
mod eval;
mod guards;
mod helpers;
mod ir;
mod mentions;
mod resolve;

pub(in crate::ts) use guards::extract_client_guard;
pub(in crate::ts) use helpers::{
    is_absence_literal, is_direct_client_init, is_global_id, is_global_undefined,
    is_safe_assign_op, is_sdk_client_class, static_member_key, unwrap_keep_non_null,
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
    pub(super) has_dynamic_writes: bool,
    pub(super) has_any_client: bool,
}

#[derive(Clone, Debug)]
pub(super) enum ResolvedBinding {
    Client(ClientSlot),
    Factory(Option<String>),
    Map(Option<String>),
    Object(ResolvedObject),
    UnprovenFactory,
    UnprovenMap,
    UnprovenObject,
    Unrelated,
}

pub(in crate::ts) struct LocalClientIndex {
    pub(in crate::ts) bindings: Arc<FxHashMap<u32, u32>>,
    resolved: FxHashMap<u32, ResolvedBinding>,
    captured_mutated: FxHashSet<u32>,
    has_eval_or_with: bool,
}

impl LocalClientIndex {
    pub(in crate::ts) fn collect(
        program: &Program<'_>,
        imports: &TsDynamoImports,
        bindings: Arc<FxHashMap<u32, u32>>,
    ) -> Self {
        let state = collect::collect_candidates(program, imports, &bindings);
        resolve::resolve_all(state, imports, bindings)
    }

    pub(super) fn resolve_ref(&self, id: &IdentifierReference<'_>) -> Option<&ResolvedBinding> {
        let bid = self.bindings.get(&id.span.start)?;
        self.resolved.get(bid)
    }

    pub(in crate::ts) fn binding_id(&self, start: u32) -> u32 {
        self.bindings.get(&start).copied().unwrap_or(start)
    }

    pub(in crate::ts) fn is_captured_mutated(&self, binding: u32) -> bool {
        self.has_eval_or_with || self.captured_mutated.contains(&binding)
    }
}
