use super::super::{CheckFactMap, DepGraph, NodeId};
use super::eager::{collect_file_iterators, push_eager_edge, IterCallbackInvocations};
use super::{direct_param_at, node_callable_key, usable_ts, DirectParamSite, PerItemParamIndex};
use crate::codebase::dependencies::extract::{
    CallableId, InvocationKind, ValueCall, ValueExpression,
};
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::fx::{FxHashMap, FxHashSet};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) type FileParamTargets =
    BTreeMap<PathBuf, FxHashMap<(usize, String), (CallableId, usize)>>;
pub(super) type EagerEdge = (CallableId, Option<(u32, String)>);
pub(super) type FileEagerParents = BTreeMap<PathBuf, FxHashMap<CallableId, Vec<EagerEdge>>>;

impl PerItemParamIndex {
    pub(super) fn call_at<'a>(
        &self,
        file: &Path,
        ts: &'a TsFileFacts,
        offset: u32,
        source_callee: &str,
    ) -> Option<&'a ValueCall> {
        let index = self
            .file_call_indices
            .get(file)?
            .get(&(offset, source_callee.to_owned()))?;
        ts.value_flow.calls.get(*index)
    }

    pub(in super::super) fn build(graph: &DepGraph, facts: &CheckFactMap) -> Self {
        let mut positions = super::positions::Positions::default();
        let mut direct_params = Vec::new();
        let mut file_params: FileParamTargets = BTreeMap::new();
        let mut param_defaults = BTreeMap::new();
        let mut file_call_indices: BTreeMap<PathBuf, FxHashMap<(u32, String), usize>> =
            BTreeMap::new();
        let mut file_eager: FileEagerParents = BTreeMap::new();
        let mut file_iter_invocations: BTreeMap<PathBuf, IterCallbackInvocations> = BTreeMap::new();
        let mut resolved_custom_methods = BTreeSet::new();
        let mut promise_override_writers = Vec::new();
        let mut callers_by_target: BTreeMap<(PathBuf, CallableId), Vec<PathBuf>> = BTreeMap::new();
        for site in graph.resolved_call_sites() {
            if !site.targets().is_empty() {
                resolved_custom_methods.insert((
                    site.file.clone(),
                    site.offset,
                    site.source_callee.clone(),
                ));
            }
            for target in site.target_nodes() {
                if let Some(key) = node_callable_key(facts, target) {
                    callers_by_target
                        .entry(key.clone())
                        .or_default()
                        .push(site.file.clone());
                    if site.invocation == InvocationKind::Call {
                        if let Some(caller) = site.caller_id {
                            let is_gen = usable_ts(facts, &site.file).is_some_and(|ts| {
                                ts.value_flow.generator_callables.contains(&key.1)
                            });
                            if key.0 == site.file && key.1 != caller && !is_gen {
                                let edge = Some((site.offset, site.source_callee.clone()));
                                push_eager_edge(
                                    file_eager.entry(site.file.clone()).or_default(),
                                    key.1,
                                    (caller, edge),
                                );
                            }
                        }
                    }
                }
            }
        }
        for file in facts.graph_file_universe() {
            let Some(ts) = usable_ts(facts, file) else {
                continue;
            };
            if ts.value_flow.callbacks.writes_promise_resolve {
                promise_override_writers.push(NodeId::file(file));
            }
            let call_indices: FxHashMap<(u32, String), usize> = ts
                .value_flow
                .calls
                .iter()
                .enumerate()
                .map(|(idx, call)| ((call.offset, call.source_callee.clone()), idx))
                .collect();
            let param_map = super::arguments::build_param_map(file, ts, &mut param_defaults);
            positions.index(file, ts, graph, &param_map);
            if !param_map.is_empty() {
                file_params.insert(file.to_path_buf(), param_map);
            }
            file_call_indices.insert(file.to_path_buf(), call_indices);
            let iter_invocations = collect_file_iterators(
                graph,
                facts,
                &mut file_eager,
                file,
                ts,
                &mut positions,
                &resolved_custom_methods,
            );
            if !iter_invocations.is_empty() {
                file_iter_invocations.insert(file.to_path_buf(), iter_invocations);
            }
        }
        for (file, param_map) in &file_params {
            let (Some(ts), Some(calls)) = (usable_ts(facts, file), file_call_indices.get(file))
            else {
                continue;
            };
            let mut seen_direct = FxHashSet::default();
            for pos in ts.per_item_calls.iter().filter(|pos| !pos.bounded_batch) {
                if let Some((owner, param_idx)) = direct_param_at(ts, param_map, calls, pos) {
                    seen_direct.insert((pos.offset, pos.callee.as_str()));
                    direct_params.push(DirectParamSite {
                        file: file.clone(),
                        offset: pos.offset,
                        line: pos.line,
                        caller_id: pos.caller_id,
                        iter_site: None,
                        owner,
                        param_idx,
                        callee: pos.callee.clone(),
                        capped_cursor_page_read: pos.capped_cursor_page_read,
                    });
                }
            }
            if let Some(iter_invocations) = file_iter_invocations.get(file) {
                let lines: FxHashMap<_, _> = ts
                    .function_calls
                    .iter()
                    .map(|call| (call.offset, call.line))
                    .collect();
                for call in &ts.value_flow.calls {
                    if call.bound
                        || seen_direct.contains(&(call.offset, call.source_callee.as_str()))
                    {
                        continue;
                    }
                    let Some(invocations) = call.context.and_then(|ctx| iter_invocations.get(&ctx))
                    else {
                        continue;
                    };
                    let ValueExpression::Named {
                        name,
                        scope: Some(scope),
                        ..
                    } = &call.callee
                    else {
                        continue;
                    };
                    if let Some(&(owner, param_idx)) = param_map.get(&(*scope, name.clone())) {
                        if call.context != Some(owner) {
                            let Some(&line) = lines.get(&call.offset) else {
                                continue;
                            };
                            for (iter_caller, iter_site) in invocations {
                                direct_params.push(DirectParamSite {
                                    file: file.clone(),
                                    offset: call.offset,
                                    line,
                                    caller_id: Some(*iter_caller),
                                    iter_site: Some(iter_site.clone()),
                                    owner,
                                    param_idx,
                                    callee: call.source_callee.clone(),
                                    capped_cursor_page_read: false,
                                });
                            }
                        }
                    }
                }
            }
        }
        Self {
            positions,
            direct_params,
            file_params,
            param_defaults,
            callers_by_target,
            file_call_indices,
            promise_override_importers: super::value_proof::promise_override_importers(
                graph,
                promise_override_writers,
            ),
            file_eager,
            mutated_exported_objects: super::resolve_member::collect_mutated_exported_objects(
                graph, facts,
            ),
        }
    }
}
