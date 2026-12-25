//! Checkout- and scope-aware state lattice for same-file helper summaries.
use super::super::model::CallIr;
use super::calls::resolve_call_arg;
use super::control::FlowState;
use super::deferrals::{join_deferrals, Deferrals};
use super::exits::join_handles;
use super::state::{HandleTarget, HelperSummary, ParamKey};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

pub(super) type AliasMap = BTreeMap<String, BTreeSet<ParamKey>>;

#[derive(Clone, Default)]
pub(super) struct SummaryCheckout {
    pub(super) keys: BTreeSet<ParamKey>,
    pub(super) requires_pool_release: bool,
    pub(super) requires_await_release: bool,
}

#[derive(Clone, Default)]
pub(super) struct SummaryState {
    pub(super) imports_driver: bool,
    pub(super) aliases: AliasMap,
    pub(super) handles: BTreeMap<String, HandleTarget>,
    pub(super) held: BTreeMap<usize, SummaryCheckout>,
    pub(super) deferred: Deferrals,
    next_id: Rc<Cell<usize>>,
}

impl SummaryState {
    pub(super) fn alloc_checkout(
        &mut self,
        keys: BTreeSet<ParamKey>,
        requires_pool_release: bool,
        requires_await_release: bool,
    ) -> usize {
        let id = self.next_id.get();
        self.next_id.set(id + 1);
        let checkout = SummaryCheckout {
            keys,
            requires_pool_release,
            requires_await_release,
        };
        self.held.insert(id, checkout);
        id
    }

    pub(super) fn clear_binding(&mut self, name: &str) {
        self.aliases.remove(name);
        self.handles.remove(name);
    }

    pub(super) fn copy_binding(&mut self, binding: &str, source: &str) {
        let keys = self.aliases.get(source).cloned();
        let handle = self.handles.get(source).copied();
        self.clear_binding(binding);
        if let Some(k) = keys {
            self.aliases.insert(binding.to_owned(), k);
        }
        if let Some(h) = handle {
            self.handles.insert(binding.to_owned(), h);
        }
    }

    pub(super) fn held_keys(&self) -> BTreeSet<ParamKey> {
        let mut out = BTreeSet::new();
        for c in self.held.values() {
            out.extend(c.keys.iter().cloned());
        }
        out
    }

    pub(super) fn release(&mut self, handle: &str, pool: Option<&str>, awaited: bool) {
        let Some(HandleTarget::Exact(id)) = self.handles.get(handle).copied() else {
            return;
        };
        let Some(held) = self.held.get(&id) else {
            return;
        };
        if (pool.is_none() && held.requires_pool_release)
            || (!awaited && held.requires_await_release)
        {
            return;
        }
        if let Some(pool_name) = pool {
            let same = self
                .aliases
                .get(pool_name)
                .is_some_and(|keys| keys.len() == 1 && keys == &held.keys);
            if !same {
                return;
            }
        }
        self.held.remove(&id);
    }

    pub(super) fn join(mut a: Self, b: Self) -> Self {
        a.deferred = join_deferrals((a.deferred, &a.held), (&b.deferred, &b.held));
        a.handles = join_handles((&a.handles, &a.held), (&b.handles, &b.held));
        for (id, c) in b.held {
            a.held
                .entry(id)
                .and_modify(|cur| {
                    cur.keys.extend(c.keys.iter().cloned());
                    cur.requires_pool_release |= c.requires_pool_release;
                    cur.requires_await_release |= c.requires_await_release;
                })
                .or_insert(c);
        }
        for (k, v) in b.aliases {
            a.aliases.entry(k).or_default().extend(v);
        }
        a
    }
}

impl FlowState for SummaryState {
    type Checkout = SummaryCheckout;

    fn join_states(a: Self, b: Self) -> Self {
        Self::join(a, b)
    }

    fn held_mut(&mut self) -> &mut BTreeMap<usize, SummaryCheckout> {
        &mut self.held
    }

    fn handles_mut(&mut self) -> &mut BTreeMap<String, HandleTarget> {
        &mut self.handles
    }

    fn deferred_mut(&mut self) -> &mut Deferrals {
        &mut self.deferred
    }
}

pub(super) fn record_keys(
    keys: &BTreeSet<ParamKey>,
    held: &BTreeSet<ParamKey>,
    out: &mut HelperSummary,
) {
    for key in keys {
        out.pool_params.insert(key.clone());
        for h in held {
            out.internal_pool_pairs.insert((h.clone(), key.clone()));
        }
    }
}

pub(super) fn summarize_call(
    call: &CallIr,
    st: &SummaryState,
    known: &BTreeMap<String, HelperSummary>,
    out: &mut HelperSummary,
) {
    out.note_external(call);
    let Some(name) = &call.local_name else {
        return;
    };
    let Some(callee) = known.get(name) else {
        if call.external_modules.is_empty() {
            let passes_pool = call
                .passed_names()
                .any(|name| st.aliases.contains_key(name));
            out.has_unresolved |= passes_pool || !st.deferred.running;
        }
        return;
    };
    let held = st.held_keys();
    for key in &callee.pool_params {
        if let Some(pkeys) = resolve_call_arg(call, key).and_then(|a| st.aliases.get(a)) {
            record_keys(pkeys, &held, out);
        }
    }
    for (k1, k2) in &callee.internal_pool_pairs {
        let p1s = resolve_call_arg(call, k1).and_then(|a| st.aliases.get(a));
        let p2s = resolve_call_arg(call, k2).and_then(|a| st.aliases.get(a));
        if let (Some(p1s), Some(p2s)) = (p1s, p2s) {
            for p1 in p1s {
                for p2 in p2s {
                    out.internal_pool_pairs.insert((p1.clone(), p2.clone()));
                }
            }
        }
    }
    extend_unique(&mut out.request_modules, &callee.request_modules);
    extend_unique(&mut out.other_modules, &callee.other_modules);
    out.package_io
        .extend(callee.package_io.clone().for_callers(&st.deferred));
    out.has_unresolved |= callee.has_unresolved;
}

pub(super) fn extend_unique(dst: &mut Vec<String>, items: &[String]) {
    for item in items {
        if !dst.contains(item) {
            dst.push(item.clone());
        }
    }
}
