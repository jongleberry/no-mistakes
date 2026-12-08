use super::config::{exempt, Sinks};
use super::traces::source_node;
use super::{CheckFactMap, DepGraph, NodeId, ResolvedCallSite, TsFactLookup};
use crate::codebase::dependencies::extract::{CallableId, ValueCall};
use crate::codebase::rules::path_filter::RulePathFilter;
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::config::v2::schema::EffectKindConfig;
use crate::fx::FxHashMap;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod emit;
mod index;
mod propagate;
mod resolve;

pub(super) use emit::{emit_findings, EmitContext};

pub(super) struct PerItemParamIndex {
    params: BTreeMap<(PathBuf, CallableId), BTreeSet<usize>>,
    param_call_sites: BTreeSet<(PathBuf, u32)>,
    callers_by_target: BTreeMap<(PathBuf, CallableId), Vec<PathBuf>>,
    file_call_indices: BTreeMap<PathBuf, FxHashMap<u32, usize>>,
}

pub(super) struct CallbackArgCandidate<'a> {
    pub site: &'a ResolvedCallSite,
    pub arg_nodes: Vec<NodeId>,
    pub direct_sink: Option<(String, bool)>,
}

impl PerItemParamIndex {
    pub(super) fn has_any(&self) -> bool {
        !self.params.is_empty()
    }

    pub(super) fn suppresses_callee_body(
        &self,
        facts: &CheckFactMap,
        site: &ResolvedCallSite,
        position_offset: u32,
        filter: &RulePathFilter,
    ) -> bool {
        let Some(owner) = site.caller_id else {
            return false;
        };
        if !self
            .param_call_sites
            .contains(&(site.file.clone(), position_offset))
            || !site.typed_from.is_empty()
            || !site.returned_from.is_empty()
            || !site.returned_member_from.is_empty()
        {
            return false;
        }
        let key = (site.file.clone(), owner);
        if !self.params.contains_key(&key) {
            return false;
        }
        let Some(callers) = self.callers_by_target.get(&key) else {
            return false;
        };
        !callers.is_empty()
            && callers
                .iter()
                .all(|caller| filter.is_match(caller) && usable_ts(facts, caller).is_some())
    }

    pub(super) fn collect_candidates<'a>(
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
                    && site.targets().all(|candidate| {
                        candidate
                            .node
                            .is_some_and(|node| excluded.binary_search(node).is_ok())
                    }))
            {
                continue;
            }
            let param_indices = self.target_param_indices(facts, site, excluded);
            if param_indices.is_empty() {
                continue;
            }
            let Some(ts) = usable_ts(facts, &site.file) else {
                continue;
            };
            let Some(call) = self.call_at(&site.file, ts, site.offset) else {
                continue;
            };
            let ctx = resolve::ResolveContext {
                graph,
                ts,
                file: &site.file,
                sinks,
                effect,
                excluded,
            };
            let mut out = resolve::ArgOutcome::default();
            for idx in param_indices {
                if call.spread_at.is_some_and(|spread| idx >= spread) {
                    continue;
                }
                if let Some(arg) = call.arguments.get(idx) {
                    resolve::resolve_arg(&ctx, arg, &mut out);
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
    ) -> Option<&'a ValueCall> {
        let index = self.file_call_indices.get(file)?.get(&offset)?;
        ts.value_flow.calls.get(*index)
    }

    fn target_param_indices(
        &self,
        facts: &CheckFactMap,
        site: &ResolvedCallSite,
        excluded: &[NodeId],
    ) -> BTreeSet<usize> {
        let mut indices = BTreeSet::new();
        for node in site.target_nodes() {
            if excluded.binary_search(node).is_ok() {
                continue;
            }
            if let Some(key) = node_callable_key(facts, node) {
                if let Some(found) = self.params.get(&key) {
                    indices.extend(found.iter().copied());
                }
            }
        }
        indices
    }
}

pub(super) fn usable_ts<'a>(facts: &'a CheckFactMap, file: &Path) -> Option<&'a TsFileFacts> {
    facts
        .get_ts_facts(file)
        .filter(|ts| ts.parse_error.is_none() && ts.operational_error.is_none())
}

pub(super) fn node_callable_key(
    facts: &CheckFactMap,
    node: &NodeId,
) -> Option<(PathBuf, CallableId)> {
    let NodeId::Symbol {
        file,
        symbol,
        callable_id,
    } = node
    else {
        return None;
    };
    if let Some(id) = callable_id {
        return Some((file.to_path_buf(), *id));
    }
    let ts = usable_ts(facts, file.as_ref())?;
    let mut matches = ts
        .callable_scope_ids
        .iter()
        .filter(|(_, scope)| scope == &**symbol)
        .map(|(id, _)| *id);
    let id = matches.next()?;
    matches.next().is_none().then_some((file.to_path_buf(), id))
}
