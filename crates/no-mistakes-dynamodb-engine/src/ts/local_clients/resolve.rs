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
    value_writes: crate::ts::value_writes::ValueWrites,
) -> LocalClientIndex {
    let mut resolver = Resolver {
        data,
        visiting: FxHashSet::default(),
        visiting_fields: FxHashSet::default(),
        visiting_methods: FxHashSet::default(),
        cyclic_methods: FxHashSet::default(),
        resolved: FxHashMap::default(),
        class_fields: FxHashMap::default(),
        class_methods: FxHashMap::default(),
        monotonic_client_vars: FxHashSet::default(),
        monotonic_class_fields: FxHashSet::default(),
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
        .chain(resolver.data.class_by_binding.keys())
        .chain(resolver.data.class_instances.keys())
        .chain(resolver.data.typed_client_vars.keys())
        .chain(resolver.data.typed_client_maps.keys())
        .copied()
        .collect();
    bids.sort_unstable();
    bids.dedup();
    for pass in 0..4 {
        resolver.resolved.clear();
        resolver.class_fields.clear();
        resolver.class_methods.clear();
        resolver.monotonic_client_vars.clear();
        resolver.monotonic_class_fields.clear();
        resolver.recheck.clear();
        for &bid in &bids {
            resolver.resolve(bid);
        }
        resolver.resolve_all_classes();
        if !resolver.recheck.is_empty() {
            let recheck: Vec<u32> = resolver.recheck.drain().collect();
            for bid in &recheck {
                resolver.resolved.remove(bid);
            }
            for bid in recheck {
                resolver.resolve(bid);
            }
            resolver.class_fields.clear();
            resolver.class_methods.clear();
            resolver.resolve_all_classes();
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
        monotonic_client_vars: resolver.monotonic_client_vars,
        reassigned: resolver.data.reassigned,
        redeclared: (resolver.data.decl_counts.into_iter())
            .filter_map(|(binding, count)| (count > 1).then_some(binding))
            .collect(),
        class_fields: resolver.class_fields,
        class_methods: resolver.class_methods,
        evidenced_client_bindings: resolver.data.evidenced_client_bindings,
        evidenced_client_factories: resolver.evidenced_client_factories,
        typed_client_arrays,
        cast_client_spans,
        has_eval_or_with: resolver.data.has_eval_or_with,
        value_writes,
    }
}

struct Resolver {
    data: CollectedCandidates,
    visiting: FxHashSet<u32>,
    visiting_fields: FxHashSet<(u32, bool, String)>,
    visiting_methods: FxHashSet<(u32, bool, String)>,
    cyclic_methods: FxHashSet<(u32, bool, String)>,
    resolved: FxHashMap<u32, ResolvedBinding>,
    class_fields: FxHashMap<(u32, bool, String), ClientSlot>,
    class_methods: FxHashMap<(u32, bool, String), ResolvedBinding>,
    monotonic_client_vars: FxHashSet<u32>,
    monotonic_class_fields: FxHashSet<(u32, bool, String)>,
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
        let result = if let Some(&class_span) = self.data.class_by_binding.get(&bid) {
            if self.single_stable(bid) {
                ResolvedBinding::Class(class_span)
            } else {
                ResolvedBinding::Unrelated
            }
        } else if let Some(&(is_const, class_bid)) = self.data.class_instances.get(&bid) {
            if is_const && self.single_stable(bid) {
                self.data
                    .class_by_binding
                    .get(&class_bid)
                    .copied()
                    .filter(|_| self.single_stable(class_bid))
                    .map_or(ResolvedBinding::Unrelated, ResolvedBinding::ClassInstance)
            } else {
                ResolvedBinding::Unrelated
            }
        } else if self.data.factories.contains_key(&bid) {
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
}

include!("resolve_const.rs");
include!("resolve_class.rs");
include!("resolve_method.rs");
include!("resolve_private_writes.rs");
include!("resolve_evidence.rs");
include!("resolve_flow.rs");
include!("resolve_map.rs");
include!("resolve_object.rs");
include!("resolve_eval.rs");
