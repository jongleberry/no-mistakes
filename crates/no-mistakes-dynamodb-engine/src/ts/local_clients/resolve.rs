use super::collect::{CollectedCandidates, ObjInitProp};
use super::helpers::eval_object_slot;
use super::ir::{ClientIr, MentionSet};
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
            return None;
        }
        let result = if self.data.factories.contains_key(&bid) {
            self.resolve_factory(bid)
        } else if self.data.maps.contains_key(&bid) {
            self.resolve_map(bid)
        } else if self.data.objects.contains_key(&bid) {
            self.resolve_object(bid)
        } else if self.data.const_inits.contains_key(&bid) {
            self.resolve_const(bid)
        } else {
            self.visiting.remove(&bid);
            return None;
        };
        self.visiting.remove(&bid);
        self.resolved.insert(bid, result.clone());
        Some(result)
    }

    fn resolve_factory(&mut self, bid: u32) -> ResolvedBinding {
        let (is_async, is_generator, linear_ret, mentions) = {
            let decl = &self.data.factories[&bid];
            (
                decl.is_async,
                decl.is_generator,
                decl.linear_ret.clone(),
                decl.mentions.clone(),
            )
        };
        let can_try = !is_async && !is_generator && self.single_stable(bid);
        if can_try {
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
        if self.mentions_client(&mentions) {
            ResolvedBinding::UnprovenFactory
        } else {
            ResolvedBinding::Unrelated
        }
    }

    fn resolve_const(&mut self, bid: u32) -> ResolvedBinding {
        let (is_const, alias_target, value, mentions) = {
            let decl = &self.data.const_inits[&bid];
            (
                decl.is_const,
                decl.alias_target,
                decl.value.clone(),
                decl.mentions.clone(),
            )
        };
        if !is_const || !self.single_stable(bid) {
            return if self.mentions_client(&mentions) {
                ResolvedBinding::Client(ClientSlot::unproven())
            } else {
                ResolvedBinding::Unrelated
            };
        }
        if let Some(target) = alias_target {
            if let Some(res @ (ResolvedBinding::Factory(_) | ResolvedBinding::UnprovenFactory)) =
                self.resolve(target)
            {
                return res;
            }
        }
        let slot = self.eval_ir(&value);
        if slot.state == ClientValue::Unrelated {
            ResolvedBinding::Unrelated
        } else {
            ResolvedBinding::Client(slot)
        }
    }
}

include!("resolve_map.rs");
include!("resolve_object.rs");
include!("resolve_eval.rs");
