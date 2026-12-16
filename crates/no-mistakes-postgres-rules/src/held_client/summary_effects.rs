use super::{CallSite, CallableKey, CompiledOptions, FileId, ProjectProjection, SummaryIndex};
use crate::held_client::model::PoolId;
use crate::held_client::pools::PoolResolver;
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(in crate::held_client) struct CallableSummary {
    pub(in crate::held_client) queried_params: FxHashSet<usize>,
    pub(in crate::held_client) queried_pools: FxHashSet<PoolId>,
    pub(in crate::held_client) has_external_call: bool,
    pub(in crate::held_client) allowed_external_calls: FxHashSet<usize>,
}

use crate::held_client::external::{allowed_external_calls, is_direct_external_call};

impl CallableSummary {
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
}
