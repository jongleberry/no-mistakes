//! Shared state lattice for native held-client flow.
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum PoolTarget {
    Pools(BTreeSet<usize>),
    Opaque(usize),
    Uncertain,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct HeldCheckout {
    pub(super) pool: PoolTarget,
    pub(super) requires_pool_release: bool,
    pub(super) requires_await_release: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HandleTarget {
    Exact(usize),
    Ambiguous,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum ParamKey {
    Pos(usize, String),
    KwOnly(String),
    Global(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct HelperSummary {
    pub(super) pool_params: BTreeSet<ParamKey>,
    pub(super) internal_pool_pairs: BTreeSet<(ParamKey, ParamKey)>,
    pub(super) external_modules: Vec<String>,
    pub(super) has_unresolved: bool,
}

impl HelperSummary {
    pub(super) fn merge_from(&mut self, other: Self) {
        self.pool_params.extend(other.pool_params);
        self.internal_pool_pairs.extend(other.internal_pool_pairs);
        for m in other.external_modules {
            if !self.external_modules.contains(&m) {
                self.external_modules.push(m);
            }
        }
        self.has_unresolved |= other.has_unresolved;
    }
}

#[derive(Clone, Default)]
pub(super) struct State {
    pub(super) pools: BTreeMap<String, PoolTarget>,
    pub(super) non_pools: BTreeSet<String>,
    pub(super) handles: BTreeMap<String, HandleTarget>,
    pub(super) closed_conns: BTreeMap<String, (String, bool)>,
    pub(super) held: BTreeMap<usize, HeldCheckout>,
    pub(super) helpers: BTreeMap<String, HelperSummary>,
    pub(super) deferred: Vec<(String, Option<String>)>,
    next_pool: Rc<Cell<usize>>,
    next_checkout: Rc<Cell<usize>>,
}

impl State {
    pub(super) fn alloc_pool(&mut self, opaque: bool) -> PoolTarget {
        let id = self.next_pool.get();
        self.next_pool.set(id + 1);
        if opaque {
            PoolTarget::Opaque(id)
        } else {
            PoolTarget::Pools(BTreeSet::from([id]))
        }
    }

    pub(super) fn alloc_checkout(
        &mut self,
        pool: PoolTarget,
        requires_pool_release: bool,
        requires_await_release: bool,
    ) -> usize {
        let id = self.next_checkout.get();
        self.next_checkout.set(id + 1);
        let checkout = HeldCheckout {
            pool,
            requires_pool_release,
            requires_await_release,
        };
        self.held.insert(id, checkout);
        id
    }

    pub(super) fn pool_conflicts(&self, target: &PoolTarget) -> Option<bool> {
        let mut uncertain = false;
        for held in self.held.values() {
            match pools_overlap(&held.pool, target) {
                Some(true) => return Some(true),
                None => uncertain = true,
                Some(false) => {}
            }
        }
        (!uncertain).then_some(false)
    }

    pub(super) fn release(&mut self, handle: &str, pool: Option<&str>, awaited: bool) {
        let Some(HandleTarget::Exact(checkout_id)) = self.handles.get(handle).copied() else {
            return;
        };
        let Some(held) = self.held.get(&checkout_id) else {
            return;
        };
        if (pool.is_none() && held.requires_pool_release)
            || (!awaited && held.requires_await_release)
        {
            return;
        }
        if let Some(pool_name) = pool {
            let same_single = match (&held.pool, self.pools.get(pool_name)) {
                (PoolTarget::Pools(h), Some(PoolTarget::Pools(r))) => r.len() == 1 && h == r,
                (PoolTarget::Opaque(h), Some(PoolTarget::Opaque(r))) => h == r,
                _ => false,
            };
            if !same_single {
                return;
            }
        }
        self.held.remove(&checkout_id);
    }

    pub(super) fn clear_binding(&mut self, name: &str) {
        self.pools.remove(name);
        self.non_pools.remove(name);
        self.handles.remove(name);
        self.closed_conns.remove(name);
        self.helpers.remove(name);
    }

    pub(super) fn join(mut a: Self, b: Self) -> Self {
        for (id, target) in b.held {
            a.held
                .entry(id)
                .and_modify(|cur| {
                    cur.pool = join_pool(&cur.pool, &target.pool);
                    cur.requires_pool_release |= target.requires_pool_release;
                    cur.requires_await_release |= target.requires_await_release;
                })
                .or_insert(target);
        }
        let pool_keys: BTreeSet<_> = a.pools.keys().chain(b.pools.keys()).cloned().collect();
        for key in pool_keys {
            match (a.pools.get(&key).cloned(), b.pools.get(&key).cloned()) {
                (Some(p1), Some(p2)) => {
                    a.pools.insert(key, join_pool(&p1, &p2));
                }
                (Some(_), None) | (None, Some(_)) => {
                    a.pools.insert(key, PoolTarget::Uncertain);
                }
                (None, None) => {}
            }
        }
        let handle_keys: BTreeSet<_> = a.handles.keys().chain(b.handles.keys()).cloned().collect();
        for key in handle_keys {
            match (a.handles.get(&key).copied(), b.handles.get(&key).copied()) {
                (Some(HandleTarget::Exact(x)), Some(HandleTarget::Exact(y))) if x == y => {}
                _ => {
                    a.handles.insert(key, HandleTarget::Ambiguous);
                }
            }
        }
        for (k, v) in b.closed_conns {
            a.closed_conns.entry(k).or_insert(v);
        }
        a.non_pools.retain(|k| b.non_pools.contains(k));
        a.helpers.retain(|k, v| b.helpers.get(k) == Some(v));
        a.deferred.retain(|def| b.deferred.contains(def));
        a
    }
}

pub(super) fn pools_overlap(a: &PoolTarget, b: &PoolTarget) -> Option<bool> {
    match (a, b) {
        (PoolTarget::Pools(x), PoolTarget::Pools(y)) => Some(!x.is_disjoint(y)),
        (PoolTarget::Opaque(x), PoolTarget::Opaque(y)) if x == y => Some(true),
        _ => None,
    }
}

fn join_pool(a: &PoolTarget, b: &PoolTarget) -> PoolTarget {
    match (a, b) {
        (PoolTarget::Pools(x), PoolTarget::Pools(y)) => {
            PoolTarget::Pools(x.union(y).copied().collect())
        }
        (PoolTarget::Opaque(x), PoolTarget::Opaque(y)) if x == y => PoolTarget::Opaque(*x),
        _ => PoolTarget::Uncertain,
    }
}
