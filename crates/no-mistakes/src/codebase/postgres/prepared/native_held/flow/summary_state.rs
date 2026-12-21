//! Checkout- and scope-aware state lattice for same-file helper summaries.
use super::super::model::CallIr;
use super::calls::resolve_call_arg;
use super::state::{HandleTarget, HelperSummary, ParamKey};
use std::collections::{BTreeMap, BTreeSet};

pub(super) type AliasMap = BTreeMap<String, BTreeSet<ParamKey>>;

#[derive(Clone, Default)]
pub(super) struct SummaryCheckout {
    pub(super) keys: BTreeSet<ParamKey>,
    pub(super) requires_pool_release: bool,
    pub(super) requires_await_release: bool,
}

#[derive(Clone, Default)]
pub(super) struct SummaryState {
    pub(super) aliases: AliasMap,
    pub(super) handles: BTreeMap<String, HandleTarget>,
    pub(super) held: BTreeMap<usize, SummaryCheckout>,
    pub(super) deferred: Vec<(String, Option<String>)>,
    next_id: usize,
}

impl SummaryState {
    pub(super) fn alloc_checkout(
        &mut self,
        keys: BTreeSet<ParamKey>,
        requires_pool_release: bool,
        requires_await_release: bool,
    ) -> usize {
        let id = self.next_id;
        self.next_id += 1;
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

    pub(super) fn cleanup_scope(
        &mut self,
        scoped: &[usize],
        saved_deferred: Option<&Vec<(String, Option<String>)>>,
    ) {
        for id in scoped {
            self.held.remove(id);
        }
        if let Some(prev) = saved_deferred {
            let local = std::mem::replace(&mut self.deferred, prev.clone());
            for (handle, pool) in local.into_iter().rev() {
                self.release(&handle, pool.as_deref(), true);
            }
        }
    }

    pub(super) fn join(mut a: Self, b: Self) -> Self {
        a.next_id = a.next_id.max(b.next_id);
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
        let hkeys: BTreeSet<_> = a.handles.keys().chain(b.handles.keys()).cloned().collect();
        for key in hkeys {
            match (a.handles.get(&key).copied(), b.handles.get(&key).copied()) {
                (Some(HandleTarget::Exact(x)), Some(HandleTarget::Exact(y))) if x == y => {}
                _ => {
                    a.handles.insert(key, HandleTarget::Ambiguous);
                }
            }
        }
        a.deferred.retain(|def| b.deferred.contains(def));
        a
    }
}

pub(super) fn merge_opt(dst: &mut Option<SummaryState>, src: SummaryState) {
    *dst = Some(match dst.take() {
        None => src,
        Some(acc) => SummaryState::join(acc, src),
    });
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
    extend_unique(&mut out.external_modules, &call.external_modules);
    let Some(name) = &call.local_name else {
        return;
    };
    let Some(callee) = known.get(name) else {
        if call.external_modules.is_empty() {
            out.has_unresolved = true;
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
    extend_unique(&mut out.external_modules, &callee.external_modules);
    out.has_unresolved |= callee.has_unresolved;
}

fn extend_unique(dst: &mut Vec<String>, items: &[String]) {
    for item in items {
        if !dst.contains(item) {
            dst.push(item.clone());
        }
    }
}
