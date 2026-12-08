use super::super::{CheckFactMap, DepGraph};
use super::propagate::{propagate_transitive, PropagateCtx};
use super::{node_callable_key, usable_ts, PerItemParamIndex};
use crate::codebase::dependencies::extract::{CallableId, ValueExpression};
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::fx::FxHashMap;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub(super) type FileParamTargets = BTreeMap<PathBuf, FxHashMap<(usize, String), (CallableId, usize)>>;
pub(super) type FileEagerParents = BTreeMap<PathBuf, FxHashMap<CallableId, CallableId>>;

const EAGER_ITERATORS: &[&str] = &[
    "map", "flatMap", "forEach", "filter", "some", "every", "reduce", "find",
];

impl PerItemParamIndex {
    pub(in super::super) fn build(graph: &DepGraph, facts: &CheckFactMap) -> Self {
        let mut params: BTreeMap<(PathBuf, CallableId), BTreeSet<usize>> = BTreeMap::new();
        let mut param_call_sites = BTreeSet::new();
        let mut file_params: FileParamTargets = BTreeMap::new();
        let mut file_call_indices: BTreeMap<PathBuf, FxHashMap<u32, usize>> = BTreeMap::new();
        let mut file_eager: FileEagerParents = BTreeMap::new();
        for file in facts.graph_file_universe() {
            let Some(ts) = usable_ts(facts, file) else {
                continue;
            };
            let call_indices: FxHashMap<u32, usize> = ts
                .value_flow
                .calls
                .iter()
                .enumerate()
                .map(|(idx, call)| (call.offset, idx))
                .collect();
            let eager = build_eager_parents(ts);
            let param_map = build_param_map(ts);
            if !param_map.is_empty() {
                for pos in &ts.per_item_calls {
                    if let Some((owner, idx)) =
                        direct_param_at(ts, &param_map, &call_indices, &eager, pos)
                    {
                        params
                            .entry((file.to_path_buf(), owner))
                            .or_default()
                            .insert(idx);
                        param_call_sites.insert((file.to_path_buf(), pos.offset));
                    }
                }
                file_params.insert(file.to_path_buf(), param_map);
            }
            file_call_indices.insert(file.to_path_buf(), call_indices);
            if !eager.is_empty() {
                file_eager.insert(file.to_path_buf(), eager);
            }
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
        let ctx = PropagateCtx {
            graph,
            facts,
            file_params: &file_params,
            file_calls: &file_call_indices,
            file_eager: &file_eager,
        };
        propagate_transitive(&ctx, &mut params, &mut param_call_sites);
        Self {
            params,
            param_call_sites,
            callers_by_target,
            file_call_indices,
        }
    }
}

fn build_param_map(ts: &TsFileFacts) -> FxHashMap<(usize, String), (CallableId, usize)> {
    ts.value_flow
        .parameters
        .iter()
        .filter(|p| p.projection.is_empty() && p.invalidated_at.is_none())
        .map(|p| ((p.scope, p.name.clone()), (p.owner, p.index)))
        .collect()
}

fn build_eager_parents(ts: &TsFileFacts) -> FxHashMap<CallableId, CallableId> {
    let mut map = FxHashMap::default();
    for call in &ts.value_flow.calls {
        let Some(parent) = call.context else { continue };
        let Some((_, method)) = call.source_callee.rsplit_once('.') else {
            continue;
        };
        if !EAGER_ITERATORS.contains(&method) {
            continue;
        }
        if let Some(ValueExpression::Callable(cb_id)) = call.arguments.first() {
            map.insert(*cb_id, parent);
        }
    }
    map
}

pub(super) fn caller_executes_within(
    mut caller_id: Option<CallableId>,
    owner: CallableId,
    eager_parents: Option<&FxHashMap<CallableId, CallableId>>,
) -> bool {
    let limit = eager_parents.map_or(0, FxHashMap::len);
    for _ in 0..=limit {
        let Some(current) = caller_id else {
            return false;
        };
        if current == owner {
            return true;
        }
        caller_id = eager_parents.and_then(|map| map.get(&current).copied());
    }
    false
}

fn direct_param_at(
    ts: &TsFileFacts,
    param_map: &FxHashMap<(usize, String), (CallableId, usize)>,
    calls: &FxHashMap<u32, usize>,
    eager: &FxHashMap<CallableId, CallableId>,
    position: &crate::codebase::dependencies::extract::PerItemCall,
) -> Option<(CallableId, usize)> {
    let (owner, idx) = if !position.is_callback {
        let call = calls
            .get(&position.offset)
            .and_then(|i| ts.value_flow.calls.get(*i))?;
        let ValueExpression::Named {
            name,
            scope: Some(scope),
            ..
        } = &call.callee
        else {
            return None;
        };
        *param_map.get(&(*scope, name.clone()))?
    } else {
        let fc = ts.function_calls.iter().find(|call| {
            call.offset == position.offset && call.is_callback && call.callee == position.callee
        })?;
        let scope = fc.callee_binding_scope?;
        *param_map.get(&(scope, position.callee.clone()))?
    };
    caller_executes_within(position.caller_id, owner, Some(eager)).then_some((owner, idx))
}
