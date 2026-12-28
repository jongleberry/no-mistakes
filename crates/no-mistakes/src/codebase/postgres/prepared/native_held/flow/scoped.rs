//! Scoped acquisition evaluation for native held-client flow.
use super::super::model::{BindingKind, NativeLang, Site, SiteKind, StmtIr};
use super::calls::record_pool_conflict;
use super::control::{eval_block, finish_scope, FlowOut, Throws};
use super::exits::{merge_opt_state, release_scoped};
use super::pool_target::PoolTarget;
use super::state::{HandleTarget, HeldCheckout, State};
use super::Direct;

pub(super) fn eval_copy(binding: &str, source: &str, st: &mut State) {
    let pool = st.pools.get(source).cloned();
    let non_pool = st.non_pools.get(source).copied();
    let handle = st.handles.get(source).copied();
    let closed = st.closed_conns.get(source).cloned();
    let helper = st.helpers.get(source).cloned();
    st.clear_binding(binding);
    if let Some(p) = pool {
        st.pools.insert(binding.to_owned(), p);
    }
    if let Some(result) = non_pool {
        st.non_pools.insert(binding.to_owned(), result);
    }
    if let Some(h) = handle {
        st.handles.insert(binding.to_owned(), h);
    }
    if let Some(c) = closed {
        st.closed_conns.insert(binding.to_owned(), c);
    }
    if let Some(f) = helper {
        st.helpers.insert(binding.to_owned(), f);
    }
}

pub(super) fn resolve_acquire_pool(
    lang: NativeLang,
    line: usize,
    callee: &str,
    pool: &str,
    st: &State,
    sites: &mut Vec<Site>,
) -> Option<PoolTarget> {
    if let Some(target) = st.pools.get(pool).cloned() {
        return Some(target);
    }
    let may_be_pool = st.imports_driver || !st.held.is_empty();
    if may_be_pool && !st.is_no_pool(pool) {
        sites.push(unproven_acquisition(lang, line, callee, st));
    }
    None
}

/// An acquisition whose pool is unknown, with or without another connection already held.
pub(super) fn unproven_acquisition(
    lang: NativeLang,
    line: usize,
    callee: &str,
    st: &State,
) -> Site {
    let kind = if st.held.is_empty() {
        SiteKind::UnprovenAcquisition
    } else {
        SiteKind::UncertainPool
    };
    Site {
        lang,
        line,
        callee: callee.to_owned(),
        kind,
    }
}

/// Reserves the checkout that opening the connection makes, and returns it: `using` ends it with
/// the block that declares the connection, wherever that block opens it.
pub(super) fn eval_create_closed(binding: &str, pool: &str, st: &mut State) -> usize {
    st.clear_binding(binding);
    let id = st.reserve_checkout();
    st.closed_conns
        .insert(binding.to_owned(), (pool.to_owned(), id));
    st.non_pools
        .insert(binding.to_owned(), BindingKind::NonPool);
    id
}

pub(super) fn eval_open_closed(
    lang: NativeLang,
    line: usize,
    callee: &str,
    handle: &str,
    st: &mut State,
    sites: &mut Vec<Site>,
) {
    let Some((pool, id)) = st.closed_conns.remove(handle) else {
        return;
    };
    if let Some(target) = resolve_acquire_pool(lang, line, callee, &pool, st, sites) {
        // On another path the same connection may be open already. It is no second one.
        st.held.remove(&id);
        record_pool_conflict(lang, line, callee, &target, st, sites);
        let checkout = HeldCheckout {
            pool: target,
            requires_pool_release: false,
            requires_await_release: false,
        };
        st.held.insert(id, checkout);
        st.non_pools.remove(handle);
        st.handles
            .insert(handle.to_owned(), HandleTarget::Exact(id));
    }
}

pub(super) fn eval_pool_query(
    lang: NativeLang,
    line: usize,
    callee: &str,
    pool: &str,
    st: &State,
    sites: &mut Vec<Site>,
) {
    if let Some(target) = st.pools.get(pool) {
        record_pool_conflict(lang, line, callee, target, st, sites);
    } else if !st.held.is_empty() && !st.is_no_pool(pool) {
        sites.push(Site {
            lang,
            line,
            callee: callee.to_owned(),
            kind: SiteKind::UncertainPool,
        });
    }
}

pub(super) fn eval_scoped_acquire(
    direct: &mut Direct<'_>,
    stmt: &StmtIr,
    st: &mut State,
    throws: Throws<'_, State>,
) -> FlowOut<State> {
    let StmtIr::ScopedAcquire {
        line,
        callee,
        pool,
        binding,
        body,
        propagates_return,
    } = stmt
    else {
        return FlowOut::normal();
    };
    let (lang, sites) = (direct.mode.lang, &mut *direct.sites);
    let Some(target) = resolve_acquire_pool(lang, *line, callee, pool, st, sites) else {
        let out = eval_block(direct, body, st, true, throws);
        return finish_scope(out, *propagates_return, st);
    };
    record_pool_conflict(lang, *line, callee, &target, st, sites);
    let id = st.alloc_checkout(target, false, false);
    let prev = binding.as_ref().and_then(|n| st.handles.remove(n));
    if let Some(name) = binding {
        st.handles.insert(name.clone(), HandleTarget::Exact(id));
    }
    let mut raised = None;
    let track = throws.is_some().then_some(&mut raised);
    let mut out = eval_block(direct, body, st, true, track);
    let exits = [Some(&mut *st), out.returns.as_mut(), raised.as_mut()];
    release_scoped(exits, Some(id), binding.as_ref(), prev);
    if let Some(acc) = throws {
        merge_opt_state(acc, raised);
    }
    finish_scope(out, *propagates_return, st)
}

/// A local Begin can return a pool without checking out a connection itself.
pub(super) fn bind_non_pool_call(st: &mut State, receiver: &str, binding: &str) {
    let result = st
        .non_pools
        .get(receiver)
        .copied()
        .unwrap_or(BindingKind::NonPool);
    st.clear_binding(binding);
    match result {
        BindingKind::Pool => {
            let target = st.alloc_pool(true);
            st.pools.insert(binding.to_owned(), target);
        }
        BindingKind::NonPool => {
            st.non_pools
                .insert(binding.to_owned(), BindingKind::NonPool);
        }
        BindingKind::Unknown => {}
    }
}
