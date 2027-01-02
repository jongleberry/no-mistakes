use super::super::config::{exempt, sink};
use super::super::traces::source_node;
use super::super::{CheckFactMap, DepGraph, NodeId, ResolvedCallSite};
use super::{
    node_callable_key, resolve, usable_ts, CallbackArgCandidate, CallbackSinks, EffectParamIndex,
    ParamIndices,
};
use no_mistakes_core::codebase::dependencies::extract::{CallableId, ValueExpression};
use no_mistakes_core::codebase::rules::path_filter::RulePathFilter;
use no_mistakes_core::config::v2::schema::EffectKindConfig;
use std::path::PathBuf;

/// A call that the policy leaves out, whatever it passes.
pub(super) fn skips(
    site: &ResolvedCallSite,
    effect: &EffectKindConfig,
    excluded: &[NodeId],
) -> bool {
    exempt(effect, &site.source_callee)
        || excluded.binary_search(&source_node(site)).is_ok()
        || (!site.targets().is_empty()
            && site
                .targets()
                .all(|c| c.node.is_some_and(|n| excluded.binary_search(n).is_ok())))
}

type TargetParam = (usize, (PathBuf, CallableId), super::Routes);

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
            || !site.typed_from().is_empty()
            || !site.returned_from().is_empty()
            || !site.returned_member_from().is_empty()
        {
            return false;
        }
        let Some(&param_owner) = self.param_call_sites.get(&(
            site.file.to_path_buf(),
            position_offset,
            site.source_callee.to_string(),
        )) else {
            return false;
        };
        let key = (site.file.to_path_buf(), param_owner);
        let Some(callers) = self
            .params
            .contains_key(&key)
            .then(|| self.shared.callers_by_target.get(&key))
            .flatten()
        else {
            return false;
        };
        !callers.is_empty()
            && callers.iter().all(|&ordinal| {
                let caller = &self.sites[ordinal].file;
                filter.is_match(caller) && usable_ts(facts, caller).is_some()
            })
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
            if !filter.is_match(&site.file) || skips(site, effect, excluded) {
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
            let Some(call) = self
                .shared
                .call_at(&site.file, ts, site.offset, &site.source_callee)
            else {
                continue;
            };
            let ctx = resolve::ResolveContext {
                graph,
                facts,
                calls: self.shared,
                entry: &site.file,
                ts,
                file: &site.file,
                sinks,
                effect,
                excluded,
                mutated_exported_objects: &self.shared.mutated_exports.changed,
                depth: 0,
                await_result: false,
            };
            let repeated = self.repetition.repeated(site);
            let callee_parameter = match &call.callee {
                ValueExpression::Named {
                    name,
                    scope: Some(scope),
                    ..
                } => self
                    .shared
                    .file_params
                    .get(site.file.as_ref())
                    .is_some_and(|params| params.contains_key(&(*scope, name.clone()))),
                _ => false,
            };
            for (params, incomplete) in [(known_params, false), (incomplete_params, true)] {
                for (idx, owner, routes) in params {
                    let outcome = self.resolve_argument(&ctx, call, idx, owner);
                    if !outcome.has_targets() && !outcome.unresolved {
                        continue;
                    }
                    let (known, incomplete) = if incomplete {
                        (Default::default(), outcome)
                    } else {
                        (outcome, Default::default())
                    };
                    candidates.push(CallbackArgCandidate {
                        site,
                        known,
                        callee_parameter,
                        incomplete,
                        routes,
                        repeated,
                        uncertain: self.repetition.uncertain(site),
                    });
                }
            }
        }
        candidates
    }

    fn target_params(
        params: &ParamIndices,
        facts: &CheckFactMap,
        site: &ResolvedCallSite,
        excluded: &[NodeId],
    ) -> Vec<TargetParam> {
        let mut by_idx = Vec::new();
        if params.is_empty() {
            return by_idx;
        }
        for node in site.target_nodes() {
            if excluded.binary_search(node).is_ok() {
                continue;
            }
            if let Some(key) = node_callable_key(facts, node) {
                if let Some(found) = params.get(&key) {
                    for (&idx, routes) in found {
                        by_idx.push((idx, key.clone(), routes.clone()));
                    }
                }
            }
        }
        by_idx
    }
}
