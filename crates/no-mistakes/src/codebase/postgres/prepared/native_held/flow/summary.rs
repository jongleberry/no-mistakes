//! Same-file helper summary collection for native held-client flow.
use super::super::model::{FuncIr, StmtIr};
use super::control::{finish_scope, FlowOut};
use super::state::{HandleTarget, HelperSummary, ParamKey};
use super::summary_control::{eval_summary_branch, eval_summary_try, release_summary_scoped};
use super::summary_state::{record_keys, summarize_call, SummaryState};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn summarize_helpers(
    funcs: &[FuncIr],
    module_pools: &BTreeSet<String>,
) -> BTreeMap<String, HelperSummary> {
    let mut map: BTreeMap<String, HelperSummary> = BTreeMap::new();
    let max_passes = funcs.len().saturating_add(2).max(4);
    let mut settled = false;
    for _ in 0..max_passes {
        let mut next: BTreeMap<String, HelperSummary> = BTreeMap::new();
        for func in funcs {
            let mut st = SummaryState::default();
            for name in module_pools {
                if !func.shadowed_params.contains(name) {
                    st.aliases.insert(
                        name.clone(),
                        BTreeSet::from([ParamKey::Global(name.clone())]),
                    );
                }
            }
            for (name, pos) in &func.pool_params {
                let key = match pos {
                    Some(i) => ParamKey::Pos(*i, name.clone()),
                    None => ParamKey::KwOnly(name.clone()),
                };
                st.aliases.insert(name.clone(), BTreeSet::from([key]));
            }
            let mut summary = HelperSummary::default();
            let _ = eval_summary_block(&func.body, &mut st, false, &map, &mut summary);
            next.entry(func.name.clone())
                .or_default()
                .merge_from(summary);
        }
        if next == map {
            settled = true;
            break;
        }
        map = next;
    }
    if !settled {
        for summary in map.values_mut() {
            summary.has_unresolved = true;
        }
    }
    map
}

pub(super) fn eval_summary_block(
    stmts: &[StmtIr],
    st: &mut SummaryState,
    runs_defers: bool,
    known: &BTreeMap<String, HelperSummary>,
    out: &mut HelperSummary,
) -> FlowOut<SummaryState> {
    eval_summary_block_with_throw(stmts, st, runs_defers, known, out, None)
}

pub(super) fn eval_summary_block_with_throw(
    stmts: &[StmtIr],
    st: &mut SummaryState,
    runs_defers: bool,
    known: &BTreeMap<String, HelperSummary>,
    out: &mut HelperSummary,
    mut may_throw: Option<&mut SummaryState>,
) -> FlowOut<SummaryState> {
    let mut scoped = Vec::new();
    let saved_def = runs_defers.then(|| std::mem::take(&mut st.deferred));
    let mut flow = FlowOut::normal();
    for stmt in stmts {
        let step = eval_summary_stmt(stmt, st, &mut scoped, known, out);
        if let Some(acc) = may_throw.as_deref_mut() {
            *acc = SummaryState::join(acc.clone(), st.clone());
        }
        flow.merge_returns(step.returns);
        if !step.fell_through {
            flow.fell_through = false;
            break;
        }
    }
    st.cleanup_scope(&scoped, saved_def.as_ref());
    if let Some(ret) = &mut flow.returns {
        ret.cleanup_scope(&scoped, saved_def.as_ref());
    }
    flow
}

fn eval_summary_stmt(
    stmt: &StmtIr,
    st: &mut SummaryState,
    scoped: &mut Vec<usize>,
    known: &BTreeMap<String, HelperSummary>,
    out: &mut HelperSummary,
) -> FlowOut<SummaryState> {
    match stmt {
        StmtIr::Copy { binding, source } => st.copy_binding(binding, source),
        StmtIr::Clobber { binding }
        | StmtIr::NewPool { binding }
        | StmtIr::OpaquePool { binding }
        | StmtIr::CreateClosed { binding, .. }
        | StmtIr::NonPool { binding } => st.clear_binding(binding),
        StmtIr::OpenClosed { .. } => {}
        StmtIr::Acquire {
            pool,
            binding,
            scoped_to_block,
            requires_pool_release,
            requires_await_release,
            ..
        } => {
            if let Some(keys) = st.aliases.get(pool).cloned() {
                record_keys(&keys, &st.held_keys(), out);
                let id = st.alloc_checkout(keys, *requires_pool_release, *requires_await_release);
                if let Some(b) = binding {
                    st.clear_binding(b);
                    st.handles.insert(b.clone(), HandleTarget::Exact(id));
                    if *scoped_to_block {
                        scoped.push(id);
                    }
                }
            }
        }
        StmtIr::PoolQuery { pool, .. } => {
            if let Some(keys) = st.aliases.get(pool) {
                record_keys(keys, &st.held_keys(), out);
            }
        }
        StmtIr::Release {
            handle,
            pool,
            awaited,
        } => st.release(handle, pool.as_deref(), *awaited),
        StmtIr::DeferRelease { handle, pool } => {
            st.deferred.push((handle.clone(), pool.clone()));
        }
        StmtIr::ScopedAcquire {
            pool,
            binding,
            body,
            propagates_return,
            ..
        } => {
            let id = st.aliases.get(pool).cloned().map(|keys| {
                record_keys(&keys, &st.held_keys(), out);
                st.alloc_checkout(keys, false, false)
            });
            let prev = binding.as_ref().and_then(|b| st.handles.remove(b));
            if let (Some(b), Some(cid)) = (binding, id) {
                st.handles.insert(b.clone(), HandleTarget::Exact(cid));
            }
            let mut body_out = eval_summary_block(body, st, true, known, out);
            release_summary_scoped(st, id, binding.as_deref(), prev);
            if let Some(ret) = &mut body_out.returns {
                release_summary_scoped(ret, id, binding.as_deref(), prev);
            }
            return finish_scope(body_out, *propagates_return, st);
        }
        StmtIr::Block {
            body,
            runs_defers,
            propagates_return,
        } => {
            let body_out = eval_summary_block(body, st, *runs_defers, known, out);
            return finish_scope(body_out, *propagates_return, st);
        }
        StmtIr::Loop { body } => {
            let base = st.clone();
            let mut iter = base.clone();
            let body_out = eval_summary_block(body, &mut iter, false, known, out);
            if body_out.fell_through {
                *st = SummaryState::join(base, iter);
            }
            return FlowOut {
                fell_through: true,
                returns: body_out.returns,
            };
        }
        StmtIr::Branch { arms, exhaustive } => {
            return eval_summary_branch(arms, *exhaustive, st, known, out);
        }
        StmtIr::Try { .. } => return eval_summary_try(stmt, st, known, out),
        StmtIr::Call(call) => summarize_call(call, st, known, out),
        StmtIr::Unanalyzable { .. } => out.has_unresolved = true,
        StmtIr::Return => {
            return FlowOut {
                fell_through: false,
                returns: Some(st.clone()),
            };
        }
    }
    FlowOut::normal()
}
