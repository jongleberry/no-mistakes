//! Shared state lattice for native held-client flow.
use super::super::go::is_request;
use super::super::model::{CallIr, Handoffs};
use super::control::FlowState;
use super::deferrals::{join_deferrals, Deferrals};
use super::exits::join_handles;
use super::package_io::PackageIo;
use super::pool_target::{join_pool, join_pools, pools_overlap, PoolTarget};
use super::summary_state::extend_unique;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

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
    /// Whether some external call of the helper is not a Go request.
    pub(super) calls_others: bool,
    pub(super) package_io: PackageIo,
    pub(super) has_unresolved: bool,
}

impl HelperSummary {
    pub(super) fn note_external(&mut self, call: &CallIr) {
        extend_unique(&mut self.external_modules, &call.external_modules);
        self.calls_others |= !call.external_modules.is_empty() && !is_request(call);
    }

    pub(super) fn merge_from(&mut self, other: Self) {
        self.pool_params.extend(other.pool_params);
        self.internal_pool_pairs.extend(other.internal_pool_pairs);
        extend_unique(&mut self.external_modules, &other.external_modules);
        self.calls_others |= other.calls_others;
        self.package_io.extend(other.package_io);
        self.has_unresolved |= other.has_unresolved;
    }
}

#[derive(Clone, Default)]
pub(super) struct State {
    pub(super) imports_driver: bool,
    pub(super) pools: BTreeMap<String, PoolTarget>,
    pub(super) non_pools: BTreeSet<String>,
    pub(super) handles: BTreeMap<String, HandleTarget>,
    /// The pool of each connection that is not open yet, and the checkout that opening it makes.
    pub(super) closed_conns: BTreeMap<String, (String, usize)>,
    pub(super) held: BTreeMap<usize, HeldCheckout>,
    pub(super) helpers: BTreeMap<String, HelperSummary>,
    pub(super) deferred: Deferrals,
    pub(super) handoffs: Handoffs,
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
        let id = self.reserve_checkout();
        let checkout = HeldCheckout {
            pool,
            requires_pool_release,
            requires_await_release,
        };
        self.held.insert(id, checkout);
        id
    }

    pub(super) fn reserve_checkout(&self) -> usize {
        self.next_checkout.replace(self.next_checkout.get() + 1)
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

    /// Whether a name that is not in `pools` needs no report.
    pub(super) fn is_no_pool(&self, name: &str) -> bool {
        self.deferred.running || self.non_pools.contains(name) || self.handles.contains_key(name)
    }

    pub(super) fn clear_binding(&mut self, name: &str) {
        self.pools.remove(name);
        self.non_pools.remove(name);
        self.handles.remove(name);
        self.closed_conns.remove(name);
        self.helpers.remove(name);
    }

    pub(super) fn join(mut a: Self, b: Self) -> Self {
        a.deferred = join_deferrals((a.deferred, &a.held), (&b.deferred, &b.held));
        a.handles = join_handles((&a.handles, &a.held), (&b.handles, &b.held));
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
        a.pools = join_pools(a.pools, b.pools);
        for (k, v) in b.closed_conns {
            a.closed_conns.entry(k).or_insert(v);
        }
        a.non_pools.retain(|k| b.non_pools.contains(k));
        a.helpers.retain(|k, v| b.helpers.get(k) == Some(v));
        a
    }
}

impl FlowState for State {
    type Checkout = HeldCheckout;

    fn join_states(a: Self, b: Self) -> Self {
        Self::join(a, b)
    }

    fn held_mut(&mut self) -> &mut BTreeMap<usize, HeldCheckout> {
        &mut self.held
    }

    fn handles_mut(&mut self) -> &mut BTreeMap<String, HandleTarget> {
        &mut self.handles
    }

    fn deferred_mut(&mut self) -> &mut Deferrals {
        &mut self.deferred
    }
}
