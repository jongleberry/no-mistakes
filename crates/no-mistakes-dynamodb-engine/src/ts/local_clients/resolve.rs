use super::collect::{CollectedCandidates, ObjInitProp, ObjectWrite};
use super::helpers::eval_object_slot;
use super::ir::{ClientIr, InlineObjEntry};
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
        cycle_hit: false,
    };
    let bids: Vec<u32> = resolver
        .data
        .factories
        .keys()
        .chain(resolver.data.maps.keys())
        .chain(resolver.data.objects.keys())
        .chain(resolver.data.const_inits.keys())
        .copied()
        .collect();
    for bid in bids {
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
    LocalClientIndex {
        bindings,
        resolved: resolver.resolved,
        captured_mutated: resolver.data.captured_mutated,
        has_eval_or_with: resolver.data.has_eval_or_with,
    }
}

struct Resolver {
    data: CollectedCandidates,
    visiting: FxHashSet<u32>,
    resolved: FxHashMap<u32, ResolvedBinding>,
    recheck: FxHashSet<u32>,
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
        let (is_async, is_generator, linear_ret, return_exprs) = {
            let decl = &self.data.factories[&bid];
            (
                decl.is_async,
                decl.is_generator,
                decl.linear_ret.clone(),
                decl.return_exprs.clone(),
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
        if return_exprs
            .iter()
            .chain(extra_returns.iter())
            .any(|expr| self.eval_ir(expr).state != ClientValue::Unrelated)
        {
            ResolvedBinding::UnprovenFactory
        } else {
            ResolvedBinding::Unrelated
        }
    }
}

include!("resolve_const.rs");
include!("resolve_map.rs");
include!("resolve_object.rs");
include!("resolve_eval.rs");
