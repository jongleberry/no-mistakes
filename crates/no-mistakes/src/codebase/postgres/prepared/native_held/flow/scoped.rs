//! Scoped acquisition evaluation for native held-client flow.
use super::super::model::{NativeLang, Site, StmtIr};
use super::calls::record_pool_conflict;
use super::control::{finish_scope, FlowOut};
use super::eval_block;
use super::state::{HandleTarget, State};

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
    let Some(target) = st.pools.get(pool).cloned() else {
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
