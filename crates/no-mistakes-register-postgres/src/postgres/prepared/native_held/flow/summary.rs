//! Same-file helper summary collection for native held-client flow.
use super::super::model::{ModuleIr, NativeLang, StmtIr};
use super::control::{eval_block, finish_scope, Engine, FlowOut, Mode, Throws};
use super::declare::{summarize_declare, summarize_hide};
use super::exits::{merge_opt_state, release_scoped};
use super::package_io::PackageIo;
use super::state::{HandleTarget, HelperSummary, ParamKey};
use super::summary_state::{record_keys, summarize_call, SummaryState};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn summarize_helpers(
    lang: NativeLang,
    module: &ModuleIr,
    module_pools: &BTreeSet<String>,
) -> BTreeMap<String, HelperSummary> {
    let mut map: BTreeMap<String, HelperSummary> = BTreeMap::new();
    let max_passes = module.funcs.len().saturating_add(2).max(4);
    let mut settled = false;
    for _ in 0..max_passes {
        let mut next: BTreeMap<String, HelperSummary> = BTreeMap::new();
        for func in &module.funcs {
            let mut st = SummaryState::default();
            st.imports_driver = module.imports_driver;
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
            let mut engine = Summary {
                mode: Mode::new(lang),
                known: &map,
                out: &mut summary,
            };
            let _ = eval_block(&mut engine, &func.body, &mut st, true, None);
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

/// Records what a helper does with its parameters and with module pools.
struct Summary<'a> {
    mode: Mode,
    known: &'a BTreeMap<String, HelperSummary>,
    out: &'a mut HelperSummary,
}

impl Engine for Summary<'_> {
    type S = SummaryState;

    fn mode(&mut self) -> &mut Mode {
        &mut self.mode
    }

    fn without_findings<R>(&mut self, run: impl FnOnce(&mut Self) -> R) -> R {
        let known = self.out.clone();
        let result = run(self);
        *self.out = known;
        result
    }

    fn step(
        &mut self,
        stmt: &StmtIr,
        st: &mut SummaryState,
        scoped_checkouts: &mut Vec<usize>,
        throws: Throws<'_, SummaryState>,
    ) -> FlowOut<SummaryState> {
        match stmt {
            StmtIr::Copy { binding, source } => st.copy_binding(binding, source),
            StmtIr::Hide {
                binding,
                outer,
                keeps_pools,
            } => summarize_hide(binding, outer.as_deref(), *keeps_pools, st),
            StmtIr::Declare {
                binding,
                source: Some(source),
            } => summarize_declare(binding, source, st),
            StmtIr::Clobber { binding }
            | StmtIr::NewPool { binding }
            | StmtIr::OpaquePool { binding }
            | StmtIr::CreateClosed { binding, .. }
            | StmtIr::GoBeginReceiver { binding, .. }
            | StmtIr::NonPool { binding } => st.clear_binding(binding),
            StmtIr::Acquire {
                pool,
                binding,
                scoped_to_block,
                requires_pool_release,
                requires_await_release,
                ..
            } => {
                if let Some(keys) = st.aliases.get(pool).cloned() {
                    record_keys(&keys, &st.held_keys(), self.out);
                    let id =
                        st.alloc_checkout(keys, *requires_pool_release, *requires_await_release);
                    if let Some(b) = binding {
                        st.clear_binding(b);
                        st.handles.insert(b.clone(), HandleTarget::Exact(id));
                        if *scoped_to_block {
                            scoped_checkouts.push(id);
                        }
                    }
                }
            }
            StmtIr::PoolQuery { pool, .. } => {
                if let Some(keys) = st.aliases.get(pool) {
                    record_keys(keys, &st.held_keys(), self.out);
                }
            }
            StmtIr::Release {
                handle,
                pool,
                awaited,
            } => st.release(handle, pool.as_deref(), *awaited),
            StmtIr::ScopedAcquire { .. } => return self.eval_scoped_acquire(stmt, st, throws),
            StmtIr::Loop { body } => {
                let mut iteration = st.clone();
                let out = eval_block(self, body, &mut iteration, false, throws);
                if out.fell_through {
                    *st = SummaryState::join(st.clone(), iteration);
                }
                return FlowOut {
                    returns: out.returns,
                    ..FlowOut::normal()
                };
            }
            StmtIr::Call(call) => summarize_call(call, st, self.known, self.out),
            StmtIr::PackageIo(call) => {
                let io = PackageIo::of_call(call).for_callers(&st.deferred);
                self.out.package_io.extend(io);
            }
            StmtIr::Unanalyzable { .. } => self.out.has_unresolved |= !st.deferred.running,
            _ => {}
        }
        FlowOut::normal()
    }
}

impl Summary<'_> {
    fn eval_scoped_acquire(
        &mut self,
        stmt: &StmtIr,
        st: &mut SummaryState,
        throws: Throws<'_, SummaryState>,
    ) -> FlowOut<SummaryState> {
        let StmtIr::ScopedAcquire {
            pool,
            binding,
            body,
            propagates_return,
            ..
        } = stmt
        else {
            return FlowOut::normal();
        };
        let id = st.aliases.get(pool).cloned().map(|keys| {
            record_keys(&keys, &st.held_keys(), self.out);
            st.alloc_checkout(keys, false, false)
        });
        let prev = binding.as_ref().and_then(|b| st.handles.remove(b));
        if let (Some(b), Some(cid)) = (binding, id) {
            st.handles.insert(b.clone(), HandleTarget::Exact(cid));
        }
        let mut raised = None;
        let track = throws.is_some().then_some(&mut raised);
        let mut out = eval_block(self, body, st, true, track);
        let exits = [Some(&mut *st), out.returns.as_mut(), raised.as_mut()];
        release_scoped(exits, id, binding.as_ref(), prev);
        if let Some(acc) = throws {
            merge_opt_state(acc, raised);
        }
        finish_scope(out, *propagates_return, st)
    }
}
