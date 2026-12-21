//! Shared state lattice for native held-client flow.
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum PoolTarget {
    Pools(BTreeSet<usize>),
    Uncertain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HandleTarget {
    Exact(usize),
    Ambiguous,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct HelperSummary {
    pub(super) pool_params: BTreeSet<usize>,
    pub(super) external_modules: Vec<String>,
    pub(super) has_unresolved: bool,
}

#[derive(Clone, Default)]
pub(super) struct State {
    pub(super) pools: BTreeMap<String, PoolTarget>,
    pub(super) handles: BTreeMap<String, HandleTarget>,
    pub(super) held: BTreeMap<usize, PoolTarget>,
    pub(super) helpers: BTreeMap<String, HelperSummary>,
    pub(super) deferred: Vec<(String, Option<String>)>,
    next_pool: usize,
    next_checkout: usize,
}

impl State {
    pub(super) fn alloc_pool(&mut self) -> PoolTarget {
        let id = self.next_pool;
        self.next_pool += 1;
        PoolTarget::Pools(BTreeSet::from([id]))
    }

    pub(super) fn alloc_checkout(&mut self, pool: PoolTarget) -> usize {
        let id = self.next_checkout;
        self.next_checkout += 1;
        self.held.insert(id, pool);
        id
    }

    pub(super) fn pool_conflicts(&self, target: &PoolTarget) -> Option<bool> {
        if self.held.is_empty() {
            return Some(false);
        }
        match target {
            PoolTarget::Uncertain => None,
            PoolTarget::Pools(ids) => {
                for held in self.held.values() {
                    match held {
                        PoolTarget::Uncertain => return None,
                        PoolTarget::Pools(held_ids) if !held_ids.is_disjoint(ids) => {
                            return Some(true);
                        }
                        PoolTarget::Pools(_) => {}
                    }
                }
                Some(false)
            }
        }
    }

    pub(super) fn release(&mut self, handle: &str, pool: Option<&str>) {
        let Some(HandleTarget::Exact(checkout_id)) = self.handles.get(handle).copied() else {
            return;
        };
        if let Some(pool_name) = pool {
            let Some(PoolTarget::Pools(rel_ids)) = self.pools.get(pool_name) else {
                return;
            };
            let Some(PoolTarget::Pools(held_ids)) = self.held.get(&checkout_id) else {
                return;
            };
            if rel_ids.len() != 1 || held_ids != rel_ids {
                return;
            }
        }
        self.held.remove(&checkout_id);
    }

    pub(super) fn clear_binding(&mut self, name: &str) {
        self.pools.remove(name);
        self.handles.remove(name);
        self.helpers.remove(name);
    }

    pub(super) fn join(mut a: Self, b: Self) -> Self {
        a.next_pool = a.next_pool.max(b.next_pool);
        a.next_checkout = a.next_checkout.max(b.next_checkout);
        for (id, target) in b.held {
            a.held
                .entry(id)
                .and_modify(|cur| *cur = join_pool(cur, &target))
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
        a.helpers.retain(|k, v| b.helpers.get(k) == Some(v));
        for def in b.deferred {
            if !a.deferred.contains(&def) {
                a.deferred.push(def);
            }
        }
        a
    }
}

fn join_pool(a: &PoolTarget, b: &PoolTarget) -> PoolTarget {
    match (a, b) {
        (PoolTarget::Pools(x), PoolTarget::Pools(y)) => {
            PoolTarget::Pools(x.union(y).copied().collect())
        }
        _ => PoolTarget::Uncertain,
    }
}
