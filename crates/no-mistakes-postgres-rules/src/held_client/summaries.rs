use super::model::{ArgExpr, CallSite, CallTarget, CallableKey, FileId, ProjectProjection};
use super::options::CompiledOptions;
use super::pool_use::{PoolUse, Reach};
use super::pools::{ExprResolution, PoolResolver};
use rustc_hash::{FxHashMap, FxHashSet};

#[path = "summary_effects.rs"]
mod summary_effects;
pub(super) use summary_effects::CallableSummary;

pub(super) struct SummaryIndex<'a> {
    project: &'a ProjectProjection,
    options: &'a CompiledOptions,
    calls_by_callable: FxHashMap<CallableKey, Vec<&'a CallSite>>,
    pools: &'a PoolResolver<'a>,
    track_allow_usage: bool,
    cache: FxHashMap<(CallableKey, bool), CallableSummary>,
}

#[path = "continuation.rs"]
mod continuation;
use continuation::Window;

impl SummaryIndex<'_> {
    // A deeper call can be a fallback that a forwarded transaction bypasses.
    // Only the immediate helper's calls have a known argument boundary here.
    pub(super) fn immediate_calls(&self, key: CallableKey) -> impl Iterator<Item = &CallSite> {
        let generator = self
            .project
            .file(key.file)
            .generator_callables
            .contains(&key.callable_id);
        self.calls_by_callable
            .get(&key)
            .into_iter()
            .flatten()
            .copied()
            .filter(move |_| !generator)
    }

    pub(super) fn summarize_inner(
        &mut self,
        key: CallableKey,
        waited: bool,
        active: &mut FxHashSet<CallableKey>,
    ) -> (CallableSummary, bool) {
        // Invoking a generator returns an iterator without running its body.
        if self
            .project
            .file(key.file)
            .generator_callables
            .contains(&key.callable_id)
        {
            return (CallableSummary::default(), false);
        }
        if let Some(cached) = self.cache.get(&(key, waited)) {
            return (cached.clone(), false);
        }
        if !active.insert(key) {
            return (CallableSummary::default(), true);
        }
        let sites = self
            .calls_by_callable
            .get(&key)
            .cloned()
            .unwrap_or_default();

        let (summary, hit_cycle) =
            self.summarize_sites(key, sites, waited, Window::BeforeRelease(None), active);
        active.remove(&key);
        if !hit_cycle {
            self.cache.insert((key, waited), summary.clone());
        }
        (summary, hit_cycle)
    }

    fn summarize_sites(
        &mut self,
        key: CallableKey,
        sites: Vec<&CallSite>,
        waited: bool,
        window: Window,
        active: &mut FxHashSet<CallableKey>,
    ) -> (CallableSummary, bool) {
        let mut summary = CallableSummary::default();
        let mut hit_cycle = false;
        let file = self.project.file(key.file);
        for site in sites {
            if let ArgExpr::Member(receiver, prop) = &site.callee_expr {
                if self.pools.options.pool_method(prop) {
                    match self
                        .pools
                        .resolve_expr(key.file, Some(key.callable_id), receiver)
                    {
                        ExprResolution::Param(index) => {
                            summary.queried_params.insert(index);
                        }
                        ExprResolution::Pool(pool_id) => {
                            let used = self.pools.pool_use(key.file, receiver, pool_id);
                            summary.queried_pools.insert(used);
                        }
                        // A typed parameter of an enclosing function is closed over.
                        ExprResolution::Other => summary.queried_pools.extend(
                            self.pools
                                .held_pool(key.file, None, receiver)
                                .map(PoolUse::from),
                        ),
                    }
                }
            }

            let synchronous = window.synchronous(site.offset);
            let overlap = site.callback_join && !synchronous;
            let waits_for_site =
                waited && (overlap || super::local_sites::joins_result(file, site));
            let external = !file.detached_results.contains(&(site.offset, site.end));
            if external {
                summary.record_external(
                    self.project,
                    self.options,
                    key.file,
                    site,
                    self.track_allow_usage,
                );
            }
            for run in super::local_sites::callback_runs(self.pools, key.file, site, waits_for_site)
            {
                let (effects, cycle) = self.callback_effects(run, synchronous, active);
                hit_cycle |= cycle;
                let reach = Reach::callback(key.file, run.target, site, run.mapper);
                let used = effects.queried_pools.into_iter();
                summary
                    .queried_pools
                    .extend(used.filter_map(|used| self.pools.reached(reach, used)));
                if external {
                    summary
                        .merge_external(effects.has_external_call, effects.allowed_external_calls);
                }
            }
            if let CallTarget::RepoCallable { callee, .. } = &site.target {
                let (callee_summary, callee_cycle) =
                    self.summarize_inner(*callee, waits_for_site, active);
                hit_cycle |= callee_cycle;
                let reach = Reach::call(key.file, *callee, site);
                let used = callee_summary.queried_pools.iter();
                summary
                    .queried_pools
                    .extend(used.filter_map(|&used| self.pools.reached(reach, used)));
                if external {
                    summary.merge_external(
                        callee_summary.has_external_call,
                        callee_summary.allowed_external_calls,
                    );
                }
                for &param_idx in &callee_summary.queried_params {
                    if site.spread_at.is_some_and(|spread| spread <= param_idx) {
                        continue;
                    }
                    let Some(arg) = site.arguments.get(param_idx) else {
                        continue;
                    };
                    match self
                        .pools
                        .resolve_expr(key.file, Some(key.callable_id), arg)
                    {
                        ExprResolution::Param(caller_idx) => {
                            summary.queried_params.insert(caller_idx);
                        }
                        ExprResolution::Pool(pool_id) => {
                            let used = self.pools.pool_use(key.file, arg, pool_id);
                            summary.queried_pools.insert(used);
                        }
                        ExprResolution::Other => summary
                            .queried_pools
                            .extend(self.pools.held_pool(key.file, None, arg).map(PoolUse::from)),
                    }
                }
            }
        }
        (summary, hit_cycle)
    }
}
