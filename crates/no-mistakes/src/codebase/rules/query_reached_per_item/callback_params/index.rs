use super::super::{CheckFactMap, DepGraph};
use super::{node_callable_key, usable_ts, PerItemParamIndex};
use crate::codebase::dependencies::extract::{CallableId, ValueCall, ValueExpression};
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::fx::FxHashMap;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

type FileParamTargets = BTreeMap<PathBuf, FxHashMap<(usize, String), (CallableId, usize)>>;

impl PerItemParamIndex {
    pub(in super::super) fn build(graph: &DepGraph, facts: &CheckFactMap) -> Self {
        let mut params: BTreeMap<(PathBuf, CallableId), BTreeSet<usize>> = BTreeMap::new();
        let mut param_call_sites = BTreeSet::new();
        let mut file_params: FileParamTargets = BTreeMap::new();
        let mut file_calls: BTreeMap<PathBuf, FxHashMap<u32, ValueCall>> = BTreeMap::new();
        for file in facts.graph_file_universe() {
            let Some(ts) = usable_ts(facts, file) else {
                continue;
            };
            let param_map = build_param_map(ts);
            if param_map.is_empty() {
                continue;
            }
            let calls: FxHashMap<u32, ValueCall> = ts
                .value_flow
                .calls
                .iter()
                .map(|call| (call.offset, call.clone()))
                .collect();
            for position in &ts.per_item_calls {
                let Some((owner, idx)) = direct_param_at(ts, &param_map, &calls, position) else {
                    continue;
                };
                params
                    .entry((file.to_path_buf(), owner))
                    .or_default()
                    .insert(idx);
                param_call_sites.insert((file.to_path_buf(), position.offset));
            }
            file_params.insert(file.to_path_buf(), param_map);
            file_calls.insert(file.to_path_buf(), calls);
        }
        let mut callers_by_target: BTreeMap<(PathBuf, CallableId), Vec<PathBuf>> = BTreeMap::new();
        for site in graph.resolved_call_sites() {
            for target in site.target_nodes() {
                if let Some(key) = node_callable_key(facts, target) {
                    callers_by_target
                        .entry(key)
                        .or_default()
                        .push(site.file.clone());
                }
            }
        }
        propagate_transitive(
            graph,
            facts,
            &file_params,
            &file_calls,
            &mut params,
            &mut param_call_sites,
        );
        Self {
            params,
            param_call_sites,
            callers_by_target,
        }
    }
}

fn build_param_map(ts: &TsFileFacts) -> FxHashMap<(usize, String), (CallableId, usize)> {
    let mut map = FxHashMap::default();
    for param in &ts.value_flow.parameters {
        if param.projection.is_empty() && param.invalidated_at.is_none() {
            map.insert((param.scope, param.name.clone()), (param.owner, param.index));
        }
    }
    map
}

fn direct_param_at(
    ts: &TsFileFacts,
    param_map: &FxHashMap<(usize, String), (CallableId, usize)>,
    calls: &FxHashMap<u32, ValueCall>,
    position: &crate::codebase::dependencies::extract::PerItemCall,
) -> Option<(CallableId, usize)> {
    if !position.is_callback {
        let call = calls.get(&position.offset)?;
        if let ValueExpression::Named {
            name,
            scope: Some(scope),
            ..
        } = &call.callee
        {
            return param_map.get(&(*scope, name.clone())).copied();
        }
        return None;
    }
    let fc = ts.function_calls.iter().find(|call| {
        call.offset == position.offset && call.is_callback && call.callee == position.callee
    })?;
    let scope = fc.callee_binding_scope?;
    param_map.get(&(scope, position.callee.clone())).copied()
}

fn propagate_transitive(
    graph: &DepGraph,
    facts: &CheckFactMap,
    file_params: &FileParamTargets,
    file_calls: &BTreeMap<PathBuf, FxHashMap<u32, ValueCall>>,
    params: &mut BTreeMap<(PathBuf, CallableId), BTreeSet<usize>>,
    param_call_sites: &mut BTreeSet<(PathBuf, u32)>,
) {
    let mut changed = !params.is_empty();
    while changed {
        changed = false;
        for site in graph.resolved_call_sites() {
            let (Some(param_map), Some(calls)) =
                (file_params.get(&site.file), file_calls.get(&site.file))
            else {
                continue;
            };
            let Some(call) = calls.get(&site.offset) else {
                continue;
            };
            let forwarded: Vec<usize> = site
                .target_nodes()
                .filter_map(|node| node_callable_key(facts, node))
                .filter_map(|key| params.get(&key))
                .flatten()
                .copied()
                .collect();
            for idx in forwarded {
                if call.spread_at.is_some_and(|spread| idx >= spread) {
                    continue;
                }
                let Some(ValueExpression::Named {
                    name,
                    scope: Some(scope),
                    ..
                }) = call.arguments.get(idx)
                else {
                    continue;
                };
                if let Some((owner, caller_idx)) = param_map.get(&(*scope, name.clone())) {
                    if params
                        .entry((site.file.clone(), *owner))
                        .or_default()
                        .insert(*caller_idx)
                    {
                        changed = true;
                    }
                    param_call_sites.insert((site.file.clone(), site.offset));
                }
            }
        }
    }
}
