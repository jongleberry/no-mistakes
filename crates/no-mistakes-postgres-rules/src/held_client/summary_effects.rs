use super::{
    CallSite, CallableKey, CompiledOptions, FileId, ProjectProjection, SummaryIndex, Window,
};
use crate::held_client::local_sites::CallbackRun;
use crate::held_client::model::PoolId;
use crate::held_client::pool_use::{PoolUse, Reach};
use crate::held_client::pools::PoolResolver;
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(in crate::held_client) struct CallableSummary {
    pub(in crate::held_client) queried_params: FxHashSet<usize>,
    pub(in crate::held_client) queried_pools: FxHashSet<PoolUse>,
    pub(in crate::held_client) has_external_call: bool,
    pub(in crate::held_client) allowed_external_calls: FxHashSet<usize>,
}

use crate::held_client::external::{allowed_external_calls, is_direct_external_call};

impl CallableSummary {
    /// The pools queried here that the caller knows as `held`, by their names here.
    pub(in crate::held_client) fn queries<'s>(
        &'s self,
        pools: &'s PoolResolver<'_>,
        reach: Reach,
        held: PoolId,
    ) -> impl Iterator<Item = PoolId> + 's {
        let known = move |used| pools.reached(reach, used).map(|used| used.pool);
        self.queried_pools
            .iter()
            .filter(move |used| known(**used) == Some(held))
            .map(|used| used.pool)
    }

    pub(super) fn record_external(
        &mut self,
        project: &ProjectProjection,
        options: &CompiledOptions,
        file: FileId,
        site: &CallSite,
        track_allow_usage: bool,
    ) {
        self.merge_external(
            is_direct_external_call(project, options, file, site),
            track_allow_usage
                .then(|| allowed_external_calls(project, options, file, site))
                .into_iter()
                .flatten(),
        );
    }

    pub(super) fn merge_external(
        &mut self,
        has_external_call: bool,
        matches: impl IntoIterator<Item = usize>,
    ) {
        self.has_external_call |= has_external_call;
        self.allowed_external_calls.extend(matches);
    }
}

impl<'a> SummaryIndex<'a> {
    pub(in crate::held_client) fn build(
        project: &'a ProjectProjection,
        options: &'a CompiledOptions,
        pools: &'a PoolResolver<'a>,
        track_allow_usage: bool,
    ) -> Self {
        let mut calls_by_callable: FxHashMap<CallableKey, Vec<&'a CallSite>> = FxHashMap::default();
        for (idx, file) in project.files.iter().enumerate() {
            let file_id = FileId(idx as u32);
            for site in &file.call_sites {
                if let Some(caller_id) = site.caller_id {
                    calls_by_callable
                        .entry(CallableKey {
                            file: file_id,
                            callable_id: caller_id,
                        })
                        .or_default()
                        .push(site);
                }
            }
        }
        Self {
            project,
            options,
            calls_by_callable,
            pools,
            track_allow_usage,
            cache: FxHashMap::default(),
        }
    }

    pub(in crate::held_client) fn summarize(
        &mut self,
        key: CallableKey,
        waited: bool,
    ) -> CallableSummary {
        let mut active = FxHashSet::default();
        self.summarize_inner(key, waited, &mut active).0
    }

    pub(in crate::held_client) fn callback_summary(
        &mut self,
        run: CallbackRun<'_>,
    ) -> CallableSummary {
        self.callback_effects(run, false, &mut FxHashSet::default())
            .0
    }

    /// What a callback does while it can still run, and whether the walk met a cycle.
    pub(super) fn callback_effects(
        &mut self,
        run: CallbackRun<'_>,
        synchronous: bool,
        active: &mut FxHashSet<CallableKey>,
    ) -> (CallableSummary, bool) {
        let target = run.target;
        let cutoff = self
            .project
            .file(target.file)
            .first_suspension
            .get(&target.callable_id)
            .map(|&(direct, guaranteed)| if synchronous { guaranteed } else { direct });
        if run.joined || !(synchronous || cutoff.is_some()) {
            return self.summarize_inner(target, run.joined, active);
        }
        if !active.insert(target) {
            return (CallableSummary::default(), true);
        }
        let prefix = self
            .calls_by_callable
            .get(&target)
            .into_iter()
            .flatten()
            .filter(|call| cutoff.is_none_or(|end| call.offset < end))
            .copied()
            .collect();
        let nested = if synchronous {
            Window::Prefix
        } else {
            Window::BeforeRelease(None)
        };
        let result = self.summarize_sites(target, prefix, false, nested, active);
        active.remove(&target);
        result
    }
}
