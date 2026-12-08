use super::super::{CheckFactMap, DepGraph};
use super::{node_callable_key, usable_ts, DirectParamSite, PerItemParamIndex};
use crate::codebase::dependencies::extract::{CallableId, ValueExpression};
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::fx::FxHashMap;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(super) type FileParamTargets = BTreeMap<PathBuf, FxHashMap<(usize, String), (CallableId, usize)>>;
pub(super) type FileEagerParents = BTreeMap<PathBuf, FxHashMap<CallableId, CallableId>>;

const EAGER_ITERATORS: &[&str] = &[
    "map", "flatMap", "forEach", "filter", "some", "every", "reduce", "find",
];

impl PerItemParamIndex {
    pub(in super::super) fn build(graph: &DepGraph, facts: &CheckFactMap) -> Self {
        let mut direct_params = Vec::new();
        let mut file_params: FileParamTargets = BTreeMap::new();
        let mut param_defaults = BTreeMap::new();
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
            let param_map = build_param_map(file, ts, &mut param_defaults);
            if !param_map.is_empty() {
                for pos in &ts.per_item_calls {
                    if let Some((owner, param_idx)) =
                        direct_param_at(ts, &param_map, &call_indices, &eager, pos)
                    {
                        direct_params.push(DirectParamSite {
                            file: file.to_path_buf(),
                            offset: pos.offset,
                            owner,
                            param_idx,
                            callee: pos.callee.clone(),
                        });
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
        Self {
            direct_params,
            file_params,
            param_defaults,
            callers_by_target,
            file_call_indices,
            file_eager,
        }
    }
}

fn build_param_map(
    file: &Path,
    ts: &TsFileFacts,
    defaults: &mut BTreeMap<(PathBuf, CallableId, usize), ValueExpression>,
) -> FxHashMap<(usize, String), (CallableId, usize)> {
    let mut map = FxHashMap::default();
    for p in &ts.value_flow.parameters {
        if !p.projection.is_empty() || p.invalidated_at.is_some() {
            continue;
        }
        if !matches!(
            p.default,
            ValueExpression::Undefined | ValueExpression::Unknown
        ) {
            defaults.insert((file.to_path_buf(), p.owner, p.index), p.default.clone());
        }
        map.insert((p.scope, p.name.clone()), (p.owner, p.index));
    }
    map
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
