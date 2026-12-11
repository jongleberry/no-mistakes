use super::super::config::{exempt, sink};
use super::super::traces::source_node;
use super::super::{CheckFactMap, DepGraph, NodeId, ResolvedCallSite};
use super::{
    node_callable_key, resolve, usable_ts, CallbackArgCandidate, CallbackSinks, EffectParamIndex,
    ParamIndices,
};
use crate::codebase::dependencies::extract::{CallableId, ValueCall};
use crate::codebase::rules::path_filter::RulePathFilter;
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::config::v2::schema::EffectKindConfig;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

impl EffectParamIndex<'_> {
    pub(in super::super) fn suppresses_callee_body(
        &self,
        facts: &CheckFactMap,
        site: &ResolvedCallSite,
        position_offset: u32,
        filter: &RulePathFilter,
        effect: &EffectKindConfig,
    ) -> bool {
        // A parameter spelled like a configured sink function keeps its body
        // finding: callers report only callbacks that visibly reach a sink,
        // so moving it would drop findings behind unresolved arguments.
        if sink(effect, &site.source_callee).is_some()
            || !site.typed_from.is_empty()
            || !site.returned_from.is_empty()
            || !site.returned_member_from.is_empty()
        {
            return false;
        }
        let Some(&param_owner) = self.param_call_sites.get(&(
            site.file.clone(),
            position_offset,
            site.source_callee.clone(),
        )) else {
            return false;
        };
        let key = (site.file.clone(), param_owner);
        let Some(callers) = self
            .params
            .contains_key(&key)
            .then(|| self.shared.callers_by_target.get(&key))
            .flatten()
        else {
            return false;
        };
        !callers.is_empty()
            && callers
                .iter()
                .all(|caller| filter.is_match(caller) && usable_ts(facts, caller).is_some())
    }

    pub(in super::super) fn collect_candidates<'a>(
        &self,
        graph: &'a DepGraph,
        facts: &CheckFactMap,
        filter: &RulePathFilter,
        sinks: CallbackSinks<'_>,
        effect: &EffectKindConfig,
        excluded: &[NodeId],
    ) -> Vec<CallbackArgCandidate<'a>> {
        if self.params.is_empty() && self.incomplete_params.is_empty() {
            return Vec::new();
        }
        let mut candidates = Vec::new();
        for site in graph.resolved_call_sites() {
            if !filter.is_match(&site.file)
                || exempt(effect, &site.source_callee)
                || excluded.binary_search(&source_node(site)).is_ok()
                || (!site.targets().is_empty()
                    && site
                        .targets()
                        .all(|c| c.node.is_some_and(|n| excluded.binary_search(n).is_ok())))
            {
                continue;
            }
            let known_params = Self::target_params(&self.params, facts, site, excluded);
            let incomplete_params =
                Self::target_params(&self.incomplete_params, facts, site, excluded);
            if known_params.is_empty() && incomplete_params.is_empty() {
                continue;
            }
            let Some(ts) = usable_ts(facts, &site.file) else {
                continue;
            };
            let Some(call) = self.call_at(&site.file, ts, site.offset, &site.source_callee) else {
                continue;
            };
            let ctx = resolve::ResolveContext {
                graph,
                facts,
                ts,
                file: &site.file,
                sinks,
                effect,
                excluded,
                mutated_exported_objects: &self.shared.mutated_exported_objects,
                depth: 0,
                runtime_value: true,
            };
            let known = self.resolve_args(&ctx, call, known_params);
            let incomplete = self.resolve_args(&ctx, call, incomplete_params);
            if known.has_targets()
                || incomplete.has_targets()
                || known.unresolved
                || incomplete.unresolved
            {
                candidates.push(CallbackArgCandidate {
                    site,
                    known,
                    incomplete,
                });
            }
        }
        candidates
    }

    fn call_at<'a>(
        &self,
        file: &Path,
        ts: &'a TsFileFacts,
        offset: u32,
        source_callee: &str,
    ) -> Option<&'a ValueCall> {
        let index = self
            .shared
            .file_call_indices
            .get(file)?
            .get(&(offset, source_callee.to_string()))?;
        ts.value_flow.calls.get(*index)
    }

    fn target_params(
        params: &ParamIndices,
        facts: &CheckFactMap,
        site: &ResolvedCallSite,
        excluded: &[NodeId],
    ) -> BTreeMap<usize, Vec<(PathBuf, CallableId)>> {
        let mut by_idx: BTreeMap<usize, Vec<(PathBuf, CallableId)>> = BTreeMap::new();
        if params.is_empty() {
            return by_idx;
        }
        for node in site.target_nodes() {
            if excluded.binary_search(node).is_ok() {
                continue;
            }
            if let Some(key) = node_callable_key(facts, node) {
                if let Some(found) = params.get(&key) {
                    for &idx in found {
                        by_idx.entry(idx).or_default().push(key.clone());
                    }
                }
            }
        }
        by_idx
    }
}
