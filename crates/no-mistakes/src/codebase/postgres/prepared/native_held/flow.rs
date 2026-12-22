//! Shared checkout identity, pool identity, and may-still-be-held flow engine.
use super::model::{ModuleIr, NativeLang, Site, SiteKind, StmtIr};
use std::collections::BTreeSet;

mod calls;
mod control;
mod scoped;
mod state;
mod summary;
mod summary_control;
mod summary_state;
use calls::{dedup_sites, eval_call, record_pool_conflict};
use control::{eval_branch, eval_loop, eval_try, finish_scope, FlowOut};
use scoped::{
    eval_copy, eval_create_closed, eval_open_closed, eval_pool_query, eval_scoped_acquire,
    resolve_acquire_pool,
};
use state::{HandleTarget, State};
use summary::summarize_helpers;

pub(super) fn analyze(lang: NativeLang, module: &ModuleIr) -> Vec<Site> {
    let mut base = State::default();
    let mut init_sites = Vec::new();
    let _ = eval_block(lang, &module.init, &mut base, &mut init_sites, false);
    let module_pools: BTreeSet<String> = base.pools.keys().cloned().collect();
    let summaries = summarize_helpers(&module.funcs, &module_pools);
    let mut sites = init_sites;
    for func in &module.funcs {
        let mut st = base.clone();
        st.helpers = summaries.clone();
        for name in &func.shadowed_params {
            st.clear_binding(name);
        }
        for (name, _) in &func.pool_params {
            st.clear_binding(name);
            let pool = st.alloc_pool(false);
            st.pools.insert(name.clone(), pool);
        }
        let _ = eval_block(lang, &func.body, &mut st, &mut sites, false);
    }
    dedup_sites(sites)
}

fn eval_block(
    lang: NativeLang,
    stmts: &[StmtIr],
    st: &mut State,
    sites: &mut Vec<Site>,
    runs_defers: bool,
) -> FlowOut {
    eval_block_with_throw(lang, stmts, st, sites, runs_defers, None)
}

fn eval_block_with_throw(
    lang: NativeLang,
    stmts: &[StmtIr],
    st: &mut State,
    sites: &mut Vec<Site>,
    runs_defers: bool,
    mut may_throw: Option<&mut State>,
) -> FlowOut {
    let mut scoped_checkouts = Vec::new();
    let saved_deferred = runs_defers.then(|| std::mem::take(&mut st.deferred));
    let mut out = FlowOut::normal();
    for stmt in stmts {
        let step = eval_stmt(lang, stmt, st, sites, &mut scoped_checkouts);
        if let Some(acc) = may_throw.as_deref_mut() {
            *acc = State::join(acc.clone(), st.clone());
        }
        out.merge_returns(step.returns);
        if !step.fell_through {
            out.fell_through = false;
            break;
        }
    }
    cleanup_scope(st, &scoped_checkouts, saved_deferred.as_ref());
    if let Some(ret) = &mut out.returns {
        cleanup_scope(ret, &scoped_checkouts, saved_deferred.as_ref());
    }
    out
}

fn cleanup_scope(
    st: &mut State,
    scoped_checkouts: &[usize],
    saved_deferred: Option<&Vec<(String, Option<String>)>>,
) {
    for id in scoped_checkouts {
        st.held.remove(id);
    }
    if let Some(prev) = saved_deferred {
        let local_defers = std::mem::replace(&mut st.deferred, prev.clone());
        for (handle, pool) in local_defers.into_iter().rev() {
            st.release(&handle, pool.as_deref(), true);
        }
    }
}

fn eval_stmt(
    lang: NativeLang,
    stmt: &StmtIr,
    st: &mut State,
    sites: &mut Vec<Site>,
    scoped_checkouts: &mut Vec<usize>,
) -> FlowOut {
    match stmt {
        StmtIr::NewPool { binding } => {
            st.clear_binding(binding);
            let pool = st.alloc_pool(false);
            st.pools.insert(binding.clone(), pool);
        }
        StmtIr::OpaquePool { binding } => {
            st.clear_binding(binding);
            let pool = st.alloc_pool(true);
            st.pools.insert(binding.clone(), pool);
        }
        StmtIr::NonPool { binding } => {
            st.clear_binding(binding);
            st.non_pools.insert(binding.clone());
        }
        StmtIr::Copy { binding, source } => eval_copy(binding, source, st),
        StmtIr::Clobber { binding } => st.clear_binding(binding),
        StmtIr::Acquire {
            line,
            callee,
            pool,
            binding,
            scoped_to_block,
            requires_pool_release,
            requires_await_release,
        } => {
            if let Some(target) = resolve_acquire_pool(lang, *line, callee, pool, st, sites) {
                record_pool_conflict(lang, *line, callee, &target, st, sites);
                let id = st.alloc_checkout(target, *requires_pool_release, *requires_await_release);
                if let Some(name) = binding {
                    st.clear_binding(name);
                    st.handles.insert(name.clone(), HandleTarget::Exact(id));
                    if *scoped_to_block {
                        scoped_checkouts.push(id);
                    }
                }
            } else if st.handles.contains_key(pool) {
                if let Some(name) = binding {
                    st.clear_binding(name);
                    st.non_pools.insert(name.clone());
                }
            }
        }
        StmtIr::CreateClosed {
            binding,
            pool,
            scoped_to_block,
        } => eval_create_closed(binding, pool, *scoped_to_block, st),
        StmtIr::OpenClosed {
            line,
            callee,
            handle,
        } => eval_open_closed(lang, *line, callee, handle, st, sites, scoped_checkouts),
        StmtIr::PoolQuery { line, callee, pool } => {
            eval_pool_query(lang, *line, callee, pool, st, sites);
        }
        StmtIr::Release {
            handle,
            pool,
            awaited,
        } => st.release(handle, pool.as_deref(), *awaited),
        StmtIr::DeferRelease { handle, pool } => {
            st.deferred.push((handle.clone(), pool.clone()));
        }
        StmtIr::ScopedAcquire { .. } => return eval_scoped_acquire(lang, stmt, st, sites),
        StmtIr::Block {
            body,
            runs_defers,
            propagates_return,
        } => {
            let out = eval_block(lang, body, st, sites, *runs_defers);
            return finish_scope(out, *propagates_return, st);
        }
        StmtIr::Call(call) => eval_call(lang, call, st, sites),
        StmtIr::Unanalyzable { line, callee } => sites.push(Site {
            lang,
            line: *line,
            callee: callee.clone(),
            kind: SiteKind::UncertainPool,
        }),
        StmtIr::Branch { arms, exhaustive } => {
            return eval_branch(lang, arms, *exhaustive, st, sites);
        }
        StmtIr::Loop { body } => return eval_loop(lang, body, st, sites),
        StmtIr::Try { .. } => return eval_try(lang, stmt, st, sites),
        StmtIr::Return => {
            return FlowOut {
                fell_through: false,
                returns: Some(st.clone()),
            };
        }
    }
    FlowOut::normal()
}
