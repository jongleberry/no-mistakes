//! Shared checkout identity, pool identity, and may-still-be-held flow engine.
use super::model::{FuncIr, NativeLang, Site, StmtIr};

mod calls;
mod state;
use calls::{eval_call, record_pool_conflict, summarize_helpers};
use state::{HandleTarget, PoolTarget, State};

pub(super) fn analyze(lang: NativeLang, funcs: &[FuncIr]) -> Vec<Site> {
    let summaries = summarize_helpers(funcs);
    let mut sites = Vec::new();
    for func in funcs {
        let mut st = State::default();
        st.helpers = summaries.clone();
        for (name, _) in &func.pool_params {
            let pool = st.alloc_pool();
            st.pools.insert(name.clone(), pool);
        }
        let _ = eval_block(lang, &func.body, &mut st, &mut sites, false);
    }
    sites
}

fn eval_block(
    lang: NativeLang,
    stmts: &[StmtIr],
    st: &mut State,
    sites: &mut Vec<Site>,
    runs_defers: bool,
) -> bool {
    let mut scoped_checkouts = Vec::new();
    let saved_deferred = runs_defers.then(|| std::mem::take(&mut st.deferred));
    let mut returned = false;
    for stmt in stmts {
        if eval_stmt(lang, stmt, st, sites, &mut scoped_checkouts) {
            returned = true;
            break;
        }
    }
    for id in scoped_checkouts {
        st.held.remove(&id);
    }
    if let Some(prev) = saved_deferred {
        let local_defers = std::mem::replace(&mut st.deferred, prev);
        for (handle, pool) in local_defers.into_iter().rev() {
            st.release(&handle, pool.as_deref());
        }
    }
    returned
}

fn eval_stmt(
    lang: NativeLang,
    stmt: &StmtIr,
    st: &mut State,
    sites: &mut Vec<Site>,
    scoped_checkouts: &mut Vec<usize>,
) -> bool {
    match stmt {
        StmtIr::NewPool { binding } => {
            st.clear_binding(binding);
            let pool = st.alloc_pool();
            st.pools.insert(binding.clone(), pool);
        }
        StmtIr::OpaquePool { binding } => {
            st.clear_binding(binding);
            st.pools.insert(binding.clone(), PoolTarget::Uncertain);
        }
        StmtIr::Copy { binding, source } => {
            let pool = st.pools.get(source).cloned();
            let handle = st.handles.get(source).copied();
            let helper = st.helpers.get(source).cloned();
            st.clear_binding(binding);
            if let Some(p) = pool {
                st.pools.insert(binding.clone(), p);
            }
            if let Some(h) = handle {
                st.handles.insert(binding.clone(), h);
            }
            if let Some(f) = helper {
                st.helpers.insert(binding.clone(), f);
            }
        }
        StmtIr::Clobber { binding } => st.clear_binding(binding),
        StmtIr::Acquire {
            line,
            callee,
            pool,
            binding,
            scoped_to_block,
        } => {
            if let Some(target) = st.pools.get(pool).cloned() {
                record_pool_conflict(lang, *line, callee, &target, st, sites);
                if let Some(name) = binding {
                    let id = st.alloc_checkout(target);
                    st.clear_binding(name);
                    st.handles.insert(name.clone(), HandleTarget::Exact(id));
                    if *scoped_to_block {
                        scoped_checkouts.push(id);
                    }
                }
            }
        }
        StmtIr::PoolQuery { line, callee, pool } => {
            if let Some(target) = st.pools.get(pool).cloned() {
                record_pool_conflict(lang, *line, callee, &target, st, sites);
            }
        }
        StmtIr::Release { handle, pool } => st.release(handle, pool.as_deref()),
        StmtIr::DeferRelease { handle, pool } => {
            st.deferred.push((handle.clone(), pool.clone()));
        }
        StmtIr::ScopedAcquire {
            line,
            callee,
            pool,
            binding,
            body,
        } => {
            if let Some(target) = st.pools.get(pool).cloned() {
                record_pool_conflict(lang, *line, callee, &target, st, sites);
                let id = st.alloc_checkout(target);
                let prev = binding.as_ref().and_then(|n| st.handles.remove(n));
                if let Some(name) = binding {
                    st.handles.insert(name.clone(), HandleTarget::Exact(id));
                }
                let _ = eval_block(lang, body, st, sites, true);
                st.held.remove(&id);
                if let Some(name) = binding {
                    st.handles.remove(name);
                    if let Some(old) = prev {
                        st.handles.insert(name.clone(), old);
                    }
                }
            } else {
                let _ = eval_block(lang, body, st, sites, true);
            }
        }
        StmtIr::Block { body, runs_defers } => {
            let _ = eval_block(lang, body, st, sites, *runs_defers);
        }
        StmtIr::Call(call) => eval_call(lang, call, st, sites),
        StmtIr::Branch { arms, exhaustive } => {
            return eval_branch(lang, arms, *exhaustive, st, sites);
        }
        StmtIr::Loop { body } => {
            let base = st.clone();
            let mut iter = base.clone();
            let _ = eval_block(lang, body, &mut iter, sites, false);
            *st = State::join(base, iter);
        }
        StmtIr::TryFinally { body, finally_body } => {
            let body_ret = eval_block(lang, body, st, sites, false);
            let fin_ret = eval_block(lang, finally_body, st, sites, false);
            return body_ret || fin_ret;
        }
        StmtIr::Return => return true,
    }
    false
}

fn eval_branch(
    lang: NativeLang,
    arms: &[Vec<StmtIr>],
    exhaustive: bool,
    st: &mut State,
    sites: &mut Vec<Site>,
) -> bool {
    let base = st.clone();
    let mut joined: Option<State> = None;
    for arm in arms {
        let mut branch = base.clone();
        if !eval_block(lang, arm, &mut branch, sites, false) {
            joined = Some(match joined {
                None => branch,
                Some(acc) => State::join(acc, branch),
            });
        }
    }
    if !exhaustive {
        joined = Some(match joined {
            None => base,
            Some(acc) => State::join(acc, base),
        });
    }
    if let Some(next) = joined {
        *st = next;
        false
    } else {
        true
    }
}
