use super::super::config::{exempt, sink, Sinks};
use super::super::traces::source_node;
use super::super::{CheckFactMap, DepGraph, NodeId, ResolvedCallSite};
use super::{node_callable_key, resolve, usable_ts, ArgOutcome, CallbackArgCandidate, EffectParamIndex};
use crate::codebase::dependencies::extract::{CallableId, ValueCall, ValueExpression};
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
        sinks: &Sinks<'_>,
        effect: &EffectKindConfig,
        excluded: &[NodeId],
    ) -> Vec<CallbackArgCandidate<'a>> {
        if self.params.is_empty() {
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
            let target_params = self.target_params(facts, site, excluded);
            if target_params.is_empty() {
                continue;
            }
            let Some(ts) = usable_ts(facts, &site.file) else {
                continue;
            };
            let Some(call) = self.call_at(&site.file, ts, site.offset, &site.source_callee)
            else {
                continue;
            };
            let mut out = ArgOutcome::default();
            for (idx, owners) in target_params {
                if call.spread_at.is_some_and(|spread| idx >= spread) {
                    continue;
                }
                let arg = ts
                    .value_flow
                    .callbacks
                    .arguments
                    .get(&(call.offset, call.end, idx))
                    .or_else(|| call.arguments.get(idx));
                match arg {
                    Some(arg) if !matches!(arg, ValueExpression::Undefined) => {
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
                        };
                        resolve::resolve_arg(&ctx, arg, &mut out);
                    }
                    _ => {
                        for (target_file, owner) in owners {
                            let Some(default_expr) = self
                                .shared
                                .param_defaults
                                .get(&(target_file.clone(), owner, idx))
                            else {
                                continue;
                            };
                            let Some(target_ts) = usable_ts(facts, &target_file) else {
                                continue;
                            };
                            let ctx = resolve::ResolveContext {
                                graph,
                                facts,
                                ts: target_ts,
                                file: &target_file,
                                sinks,
                                effect,
                                excluded,
                                mutated_exported_objects: &self.shared.mutated_exported_objects,
                                depth: 0,
                            };
                            resolve::resolve_arg(&ctx, default_expr, &mut out);
                        }
                    }
                }
            }
            if !out.arg_nodes.is_empty() || out.direct_sink.is_some() {
                candidates.push(CallbackArgCandidate {
                    site,
                    arg_nodes: out.arg_nodes,
                    direct_sink: out.direct_sink,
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
        &self,
        facts: &CheckFactMap,
        site: &ResolvedCallSite,
        excluded: &[NodeId],
    ) -> BTreeMap<usize, Vec<(PathBuf, CallableId)>> {
        let mut by_idx: BTreeMap<usize, Vec<(PathBuf, CallableId)>> = BTreeMap::new();
        for node in site.target_nodes() {
            if excluded.binary_search(node).is_ok() {
                continue;
            }
            if let Some(key) = node_callable_key(facts, node) {
                if let Some(found) = self.params.get(&key) {
                    for &idx in found {
                        by_idx.entry(idx).or_default().push(key.clone());
                    }
                }
            }
        }
        by_idx
    }
}
