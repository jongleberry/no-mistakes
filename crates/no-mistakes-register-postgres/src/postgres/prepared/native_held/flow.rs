//! Shared checkout identity, pool identity, and may-still-be-held flow engine.
use super::model::{BindingKind, ModuleIr, NativeLang, Site, StmtIr};
use std::collections::BTreeSet;

mod branch;
mod calls;
mod cleanup;
mod control;
mod declare;
mod deferrals;
mod exits;
mod handler_entry;
mod handoff;
mod helper_sites;
mod helper_summary;
mod loops;
mod outcome;
mod package_io;
mod pool_target;
mod raised;
mod scoped;
mod state;
mod summary;
mod summary_state;
mod try_stmt;
use calls::{dedup_sites, record_pool_conflict};
use control::{eval_block, Engine, FlowOut, Mode, Throws};
use handoff::{eval_handoff, eval_request};
use scoped::{
    eval_copy, eval_create_closed, eval_open_closed, eval_pool_query, eval_scoped_acquire,
    resolve_acquire_pool, unproven_acquisition,
};
use state::{HandleTarget, State};
use summary::summarize_helpers;

pub(super) fn analyze(lang: NativeLang, module: &ModuleIr) -> Vec<Site> {
    let mut base = State::default();
    base.imports_driver = module.imports_driver;
    let mut sites = Vec::new();
    let mut direct = Direct {
        mode: Mode::new(lang),
        sites: &mut sites,
    };
    let _ = eval_block(&mut direct, &module.init, &mut base, false, None);
    let module_pools: BTreeSet<String> = base.pools.keys().cloned().collect();
    let summaries = summarize_helpers(lang, module, &module_pools);
    for func in &module.funcs {
        let mut st = base.clone();
        st.helpers = summaries.clone();
        st.handoffs = module.handoffs.clone();
        for name in &func.shadowed_params {
            st.clear_binding(name);
        }
        for (name, _) in &func.pool_params {
            st.clear_binding(name);
            let pool = st.alloc_pool(false);
            st.pools.insert(name.clone(), pool);
        }
        // An error that leaves a Swift function still runs its `defer` bodies.
        let mut raised = None;
        let throws = (lang == NativeLang::Swift).then_some(&mut raised);
        let _ = eval_block(&mut direct, &func.body, &mut st, true, throws);
    }
    dedup_sites(sites)
}

/// Follows one function and records the calls made while a checkout may be held.
struct Direct<'a> {
    mode: Mode,
    sites: &'a mut Vec<Site>,
}

impl Engine for Direct<'_> {
    type S = State;

    fn mode(&mut self) -> &mut Mode {
        &mut self.mode
    }

    fn without_findings<R>(&mut self, run: impl FnOnce(&mut Self) -> R) -> R {
        let known = self.sites.len();
        let result = run(self);
        self.sites.truncate(known);
        result
    }

    fn step(
        &mut self,
        stmt: &StmtIr,
        st: &mut State,
        scoped_checkouts: &mut Vec<usize>,
        throws: Throws<'_, State>,
    ) -> FlowOut<State> {
        let lang = self.mode.lang;
        let sites = &mut *self.sites;
        match stmt {
            StmtIr::NewPool { binding } | StmtIr::OpaquePool { binding } => {
                st.clear_binding(binding);
                let pool = st.alloc_pool(matches!(stmt, StmtIr::OpaquePool { .. }));
                st.pools.insert(binding.clone(), pool);
            }
            StmtIr::NonPool { binding } => {
                st.clear_binding(binding);
                st.non_pools.insert(binding.clone(), BindingKind::NonPool);
            }
            StmtIr::GoBeginReceiver { binding, result } => {
                st.clear_binding(binding);
                st.non_pools.insert(binding.clone(), *result);
            }
            StmtIr::Copy { binding, source } => eval_copy(binding, source, st),
            StmtIr::Clobber { binding } => st.clear_binding(binding),
            StmtIr::Hide {
                binding,
                outer,
                keeps_pools,
            } => declare::eval_hide(binding, outer.as_deref(), *keeps_pools, st),
            StmtIr::Declare {
                binding,
                source: Some(source),
            } => declare::eval_declare(binding, source, st),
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
                    let id =
                        st.alloc_checkout(target, *requires_pool_release, *requires_await_release);
                    if let Some(name) = binding {
                        st.clear_binding(name);
                        st.handles.insert(name.clone(), HandleTarget::Exact(id));
                        scoped_checkouts.extend(scoped_to_block.then_some(id));
                    } else {
                        st.deferred.mark_uncertain(id);
                    }
                } else if st.handles.contains_key(pool)
                    || (matches!(lang, NativeLang::Go)
                        && callee.ends_with(".Begin")
                        && st.non_pools.contains_key(pool))
                {
                    if let Some(name) = binding {
                        scoped::bind_non_pool_call(st, pool, name);
                    }
                }
            }
            StmtIr::CreateClosed {
                binding,
                pool,
                scoped_to_block,
            } => {
                let id = eval_create_closed(binding, pool, st);
                scoped_checkouts.extend(scoped_to_block.then_some(id));
            }
            StmtIr::OpenClosed {
                line,
                callee,
                handle,
            } => eval_open_closed(lang, *line, callee, handle, st, sites),
            StmtIr::PoolQuery { line, callee, pool } => {
                eval_pool_query(lang, *line, callee, pool, st, sites);
            }
            StmtIr::Release {
                handle,
                pool,
                awaited,
            } => st.release(handle, pool.as_deref(), *awaited),
            StmtIr::ScopedAcquire { .. } => return eval_scoped_acquire(self, stmt, st, throws),
            StmtIr::Call(call) => eval_handoff(lang, call, st, sites),
            StmtIr::Handoff { args } => handoff::note_handoff(lang, args, st),
            StmtIr::PackageIo(call) => eval_request(lang, call, st, sites),
            StmtIr::Unanalyzable { line, callee } if !st.deferred.running => {
                sites.push(unproven_acquisition(lang, *line, callee, st));
            }
            StmtIr::Loop { body } => return self.eval_loop(body, st, throws),
            _ => {}
        }
        FlowOut::normal()
    }
}
