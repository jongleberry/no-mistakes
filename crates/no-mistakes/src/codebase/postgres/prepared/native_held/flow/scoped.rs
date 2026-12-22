//! Scoped acquisition evaluation for native held-client flow.
use super::super::model::{NativeLang, Site, SiteKind, StmtIr};
use super::calls::record_pool_conflict;
use super::control::{finish_scope, FlowOut};
use super::eval_block;
use super::state::{HandleTarget, PoolTarget, State};

pub(super) fn eval_copy(binding: &str, source: &str, st: &mut State) {
    let pool = st.pools.get(source).cloned();
    let non_pool = st.non_pools.contains(source);
    let handle = st.handles.get(source).copied();
    let closed = st.closed_conns.get(source).cloned();
    let helper = st.helpers.get(source).cloned();
    st.clear_binding(binding);
    if let Some(p) = pool {
        st.pools.insert(binding.to_owned(), p);
    }
    if non_pool {
        st.non_pools.insert(binding.to_owned());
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
    if st.non_pools.contains(pool) || st.handles.contains_key(pool) {
        return None;
    }
    sites.push(Site {
        lang,
        line,
        callee: callee.to_owned(),
        kind: SiteKind::UncertainPool,
    });
    None
}

pub(super) fn eval_create_closed(binding: &str, pool: &str, scoped_to_block: bool, st: &mut State) {
    st.clear_binding(binding);
    st.closed_conns
        .insert(binding.to_owned(), (pool.to_owned(), scoped_to_block));
    st.non_pools.insert(binding.to_owned());
}

pub(super) fn eval_open_closed(
    lang: NativeLang,
    line: usize,
    callee: &str,
    handle: &str,
    st: &mut State,
    sites: &mut Vec<Site>,
    scoped_checkouts: &mut Vec<usize>,
) {
    let Some((pool, scoped_to_block)) = st.closed_conns.remove(handle) else {
        return;
    };
    if let Some(target) = resolve_acquire_pool(lang, line, callee, &pool, st, sites) {
        record_pool_conflict(lang, line, callee, &target, st, sites);
        let id = st.alloc_checkout(target, false, false);
        st.non_pools.remove(handle);
        st.handles
            .insert(handle.to_owned(), HandleTarget::Exact(id));
        if scoped_to_block {
            scoped_checkouts.push(id);
        }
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
    } else if !st.held.is_empty() && !st.non_pools.contains(pool) && !st.handles.contains_key(pool)
    {
        sites.push(Site {
            lang,
            line,
            callee: callee.to_owned(),
            kind: SiteKind::UncertainPool,
        });
    }
}

pub(super) fn eval_scoped_acquire(
    lang: NativeLang,
    stmt: &StmtIr,
    st: &mut State,
    sites: &mut Vec<Site>,
) -> FlowOut {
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
    let Some(target) = resolve_acquire_pool(lang, *line, callee, pool, st, sites) else {
        let out = eval_block(lang, body, st, sites, true);
        return finish_scope(out, *propagates_return, st);
    };
    record_pool_conflict(lang, *line, callee, &target, st, sites);
    let id = st.alloc_checkout(target, false, false);
    let prev = binding.as_ref().and_then(|n| st.handles.remove(n));
    if let Some(name) = binding {
        st.handles.insert(name.clone(), HandleTarget::Exact(id));
    }
    let mut out = eval_block(lang, body, st, sites, true);
    release_scoped_handle(st, id, binding.as_deref(), prev);
    if let Some(ret) = &mut out.returns {
        release_scoped_handle(ret, id, binding.as_deref(), prev);
    }
    finish_scope(out, *propagates_return, st)
}

fn release_scoped_handle(
    st: &mut State,
    id: usize,
    binding: Option<&str>,
    prev: Option<HandleTarget>,
) {
    st.held.remove(&id);
    if let Some(name) = binding {
        st.handles.remove(name);
        if let Some(old) = prev {
            st.handles.insert(name.to_owned(), old);
        }
    }
}
