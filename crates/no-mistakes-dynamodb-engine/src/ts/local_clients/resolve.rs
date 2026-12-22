use super::collect::{CollectedCandidates, ObjInitProp, ObjectWrite, ObjectWriteOp};
use super::evidence::{ClientUseTarget, EntriesIr};
use super::helpers::eval_object_slot;
use super::ir::{ClientIr, InlineObjEntry};
use super::types::TypeHint;
use super::{ClientSlot, ClientValue, LocalClientIndex, ResolvedBinding, ResolvedObject};
use crate::ts::imports::TsDynamoImports;
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;

pub(super) fn resolve_all(
    data: CollectedCandidates,
    _imports: &TsDynamoImports,
    bindings: Arc<FxHashMap<u32, u32>>,
) -> LocalClientIndex {
    let mut resolver = Resolver {
        data,
        visiting: FxHashSet::default(),
        resolved: FxHashMap::default(),
        recheck: FxHashSet::default(),
        evidenced_client_factories: FxHashSet::default(),
        cycle_hit: false,
    };
    let mut bids: Vec<u32> = resolver
        .data
        .factories
        .keys()
        .chain(resolver.data.maps.keys())
        .chain(resolver.data.objects.keys())
        .chain(resolver.data.const_inits.keys())
        .chain(resolver.data.typed_client_vars.keys())
        .chain(resolver.data.typed_client_maps.keys())
        .copied()
        .collect();
    bids.sort_unstable();
    bids.dedup();
    for pass in 0..4 {
        resolver.resolved.clear();
        resolver.recheck.clear();
        for &bid in &bids {
            resolver.resolve(bid);
        }
        if !resolver.recheck.is_empty() {
            let recheck: Vec<u32> = resolver.recheck.drain().collect();
            for bid in &recheck {
                resolver.resolved.remove(bid);
            }
            for bid in recheck {
                resolver.resolve(bid);
            }
        }
        let changed = resolver.propagate_use_evidence();
        if !changed || pass == 3 {
            break;
        }
    }
    let typed_client_arrays = resolver.resolve_typed_client_arrays();
    let cast_client_spans = resolver.resolve_cast_client_spans();
    LocalClientIndex {
        bindings,
        resolved: resolver.resolved,
        captured_mutated: resolver.data.captured_mutated,
        evidenced_client_bindings: resolver.data.evidenced_client_bindings,
        evidenced_client_factories: resolver.evidenced_client_factories,
        typed_client_arrays,
        cast_client_spans,
        has_eval_or_with: resolver.data.has_eval_or_with,
    }
}

struct Resolver {
    data: CollectedCandidates,
    visiting: FxHashSet<u32>,
    resolved: FxHashMap<u32, ResolvedBinding>,
    recheck: FxHashSet<u32>,
    evidenced_client_factories: FxHashSet<u32>,
    cycle_hit: bool,
}

impl Resolver {
    fn single_stable(&self, bid: u32) -> bool {
        !self.data.has_eval_or_with
            && !self.data.reassigned.contains(&bid)
            && self.data.decl_counts.get(&bid).copied().unwrap_or(0) <= 1
    }

    fn resolve(&mut self, bid: u32) -> Option<ResolvedBinding> {
        if let Some(done) = self.resolved.get(&bid) {
            return Some(done.clone());
        }
        if !self.visiting.insert(bid) {
            self.cycle_hit = true;
            return None;
        }
        let prev_cycle = std::mem::replace(&mut self.cycle_hit, false);
        let result = if self.data.factories.contains_key(&bid) {
            self.resolve_factory(bid)
        } else if self.data.maps.contains_key(&bid) {
            self.resolve_map(bid)
        } else if self.data.objects.contains_key(&bid) {
            self.resolve_object(bid)
        } else if self.data.const_inits.contains_key(&bid) {
            self.resolve_const(bid)
        } else if self
            .data
            .typed_client_maps
            .get(&bid)
            .cloned()
            .is_some_and(|h| self.hint_is_client(&h))
        {
            ResolvedBinding::UnprovenMap
        } else if self
            .data
            .typed_client_vars
            .get(&bid)
            .cloned()
            .is_some_and(|h| self.hint_is_client(&h))
        {
            ResolvedBinding::Client(ClientSlot::unproven())
        } else {
            self.cycle_hit = prev_cycle;
            self.visiting.remove(&bid);
            return None;
        };
        if self.cycle_hit {
            self.recheck.insert(bid);
        }
        self.cycle_hit |= prev_cycle;
        self.visiting.remove(&bid);
        self.resolved.insert(bid, result.clone());
        Some(result)
    }

    fn resolve_factory(&mut self, bid: u32) -> ResolvedBinding {
        let (is_async, is_generator, linear_ret, return_exprs, ret_hint) = {
            let decl = &self.data.factories[&bid];
            (
                decl.is_async,
                decl.is_generator,
                decl.linear_ret.clone(),
                decl.return_exprs.clone(),
                decl.return_type_hint.clone(),
            )
        };
        let extra_returns = self
            .data
            .assigned_factory_returns
            .get(&bid)
            .cloned()
            .unwrap_or_default();
        if !is_async && !is_generator && self.single_stable(bid) {
            if let Some(ret) = linear_ret {
                let slot = self.eval_ir(&ret);
                if slot.state == ClientValue::Client {
                    return ResolvedBinding::Factory(slot.wrapper);
                }
                if slot.state != ClientValue::Unrelated {
                    return ResolvedBinding::UnprovenFactory;
                }
            }
        }
        let all_returns: Vec<ClientIr> = return_exprs.into_iter().chain(extra_returns).collect();
        if self.hint_is_client(&ret_hint)
            || self.evidenced_client_factories.contains(&bid)
            || all_returns
                .iter()
                .any(|expr| self.eval_ir(expr).state != ClientValue::Unrelated)
        {
            return ResolvedBinding::UnprovenFactory;
        }
        if let Some((param_indices, rest_from, unproven)) =
            self.resolve_passthrough(bid, &all_returns)
        {
            return if unproven {
                ResolvedBinding::UnprovenFactory
            } else {
                ResolvedBinding::PassThroughFactory {
                    param_indices,
                    rest_from,
                }
            };
        }
        ResolvedBinding::Unrelated
    }
}

include!("resolve_const.rs");
include!("resolve_evidence.rs");
include!("resolve_map.rs");
include!("resolve_object.rs");
include!("resolve_eval.rs");
