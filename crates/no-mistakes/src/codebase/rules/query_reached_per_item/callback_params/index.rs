use super::super::{CheckFactMap, DepGraph};
use super::{node_callable_key, usable_ts, DirectParamSite, PerItemParamIndex};
use crate::codebase::dependencies::extract::{CallableId, InvocationKind, ValueExpression};
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::fx::{FxHashMap, FxHashSet};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(super) type FileParamTargets = BTreeMap<PathBuf, FxHashMap<(usize, String), (CallableId, usize)>>;
pub(super) type FileEagerParents = BTreeMap<PathBuf, FxHashMap<CallableId, Vec<CallableId>>>;

const EAGER_ITERATORS: &[&str] = &[
    "map", "flatMap", "forEach", "filter", "some", "every", "reduce", "find",
];

impl PerItemParamIndex {
    pub(in super::super) fn build(graph: &DepGraph, facts: &CheckFactMap) -> Self {
        let mut direct_params = Vec::new();
        let mut file_params: FileParamTargets = BTreeMap::new();
        let mut param_defaults = BTreeMap::new();
        let mut file_call_indices: BTreeMap<PathBuf, FxHashMap<(u32, String), usize>> =
            BTreeMap::new();
        let mut file_eager: FileEagerParents = BTreeMap::new();
        for file in facts.graph_file_universe() {
            let Some(ts) = usable_ts(facts, file) else {
                continue;
            };
            let call_indices: FxHashMap<(u32, String), usize> = ts
                .value_flow
                .calls
                .iter()
                .enumerate()
                .map(|(idx, call)| ((call.offset, call.source_callee.clone()), idx))
                .collect();
            let eager = build_eager_parents(ts);
            let param_map = build_param_map(file, ts, &mut param_defaults);
            if !param_map.is_empty() {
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
                        .entry(key.clone())
                        .or_default()
                        .push(site.file.clone());
                    if site.invocation == InvocationKind::Call {
                        if let Some(caller) = site.caller_id {
                            if key.0 == site.file && key.1 != caller {
                                let parents = file_eager
                                    .entry(site.file.clone())
                                    .or_default()
                                    .entry(key.1)
                                    .or_default();
                                if !parents.contains(&caller) {
                                    parents.push(caller);
                                }
                            }
                        }
                    }
                }
            }
        }
        for (file, param_map) in &file_params {
            let Some(ts) = usable_ts(facts, file) else {
                continue;
            };
            let Some(call_indices) = file_call_indices.get(file) else {
                continue;
            };
            let eager = file_eager.get(file);
            for pos in &ts.per_item_calls {
                if let Some((owner, param_idx)) =
                    direct_param_at(ts, param_map, call_indices, eager, pos)
                {
                    direct_params.push(DirectParamSite {
                        file: file.clone(),
                        offset: pos.offset,
                        owner,
                        param_idx,
                        callee: pos.callee.clone(),
                    });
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

fn build_eager_parents(ts: &TsFileFacts) -> FxHashMap<CallableId, Vec<CallableId>> {
    let mut map: FxHashMap<CallableId, Vec<CallableId>> = FxHashMap::default();
    for call in &ts.value_flow.calls {
        let Some(parent) = call.context else { continue };
        let Some((_, method)) = call.source_callee.rsplit_once('.') else {
            continue;
        };
        if !EAGER_ITERATORS.contains(&method) {
            continue;
        }
        if let Some(ValueExpression::Callable(cb_id)) = call.arguments.first() {
            let parents = map.entry(*cb_id).or_default();
            if !parents.contains(&parent) {
                parents.push(parent);
            }
        }
    }
    map
}

pub(super) fn caller_executes_within(
    caller_id: Option<CallableId>,
    owner: CallableId,
    eager_parents: Option<&FxHashMap<CallableId, Vec<CallableId>>>,
) -> bool {
    let Some(start) = caller_id else {
        return false;
    };
    let mut stack = vec![start];
    let mut visited = FxHashSet::default();
    while let Some(current) = stack.pop() {
        if current == owner {
            return true;
        }
        if !visited.insert(current) {
            continue;
        }
        if let Some(parents) = eager_parents.and_then(|map| map.get(&current)) {
            stack.extend(parents.iter().copied());
        }
    }
    false
}

fn direct_param_at(
    ts: &TsFileFacts,
    param_map: &FxHashMap<(usize, String), (CallableId, usize)>,
    calls: &FxHashMap<(u32, String), usize>,
    eager: Option<&FxHashMap<CallableId, Vec<CallableId>>>,
    position: &crate::codebase::dependencies::extract::PerItemCall,
) -> Option<(CallableId, usize)> {
    let (owner, idx) = if !position.is_callback {
        let call = calls
            .get(&(position.offset, position.callee.clone()))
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
    caller_executes_within(position.caller_id, owner, eager).then_some((owner, idx))
}
