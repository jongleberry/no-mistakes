use super::super::{CheckFactMap, DepGraph};
use super::propagate::caller_executes_within;
use super::{
    direct_param_at, node_callable_key, usable_ts, DirectParamSite, PerItemParamIndex,
};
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
        let mut file_iterator_cbs: BTreeMap<PathBuf, FxHashSet<CallableId>> = BTreeMap::new();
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
            let iter_cbs = super::named_iter_callbacks(ts);
            if !iter_cbs.is_empty() {
                file_iterator_cbs.insert(file.to_path_buf(), iter_cbs);
            }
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
                            if key.0 == site.file
                                && key.1 != caller
                                && !usable_ts(facts, &site.file).is_some_and(|ts| {
                                    ts.value_flow.generator_callables.contains(&key.1)
                                })
                            {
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
            let (Some(ts), Some(calls)) = (usable_ts(facts, file), file_call_indices.get(file))
            else {
                continue;
            };
            let eager = file_eager.get(file);
            let mut seen_direct = FxHashSet::default();
            for pos in &ts.per_item_calls {
                if let Some((owner, param_idx)) = direct_param_at(ts, param_map, calls, eager, pos)
                {
                    seen_direct.insert((pos.offset, pos.callee.as_str()));
                    direct_params.push(DirectParamSite {
                        file: file.clone(),
                        offset: pos.offset,
                        owner,
                        param_idx,
                        callee: pos.callee.clone(),
                    });
                }
            }
            if let Some(iter_cbs) = file_iterator_cbs.get(file) {
                for call in &ts.value_flow.calls {
                    if call.bound
                        || !call.context.is_some_and(|ctx| iter_cbs.contains(&ctx))
                        || seen_direct.contains(&(call.offset, call.source_callee.as_str()))
                    {
                        continue;
                    }
                    let ValueExpression::Named {
                        name,
                        scope: Some(scope),
                        ..
                    } = &call.callee
                    else {
                        continue;
                    };
                    if let Some(&(owner, param_idx)) = param_map.get(&(*scope, name.clone())) {
                        if call.context != Some(owner)
                            && caller_executes_within(call.context, owner, eager)
                        {
                            direct_params.push(DirectParamSite {
                                file: file.clone(),
                                offset: call.offset,
                                owner,
                                param_idx,
                                callee: call.source_callee.clone(),
                            });
                        }
                    }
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
        let cb_id = match call.arguments.first() {
            Some(ValueExpression::Callable(id)) => Some(*id),
            Some(ValueExpression::Named {
                name,
                scope: Some(scope),
                ..
            }) => super::exact_local_callable(ts, name, *scope),
            _ => None,
        };
        if let Some(cb_id) = cb_id.filter(|id| !ts.value_flow.generator_callables.contains(id)) {
            let parents = map.entry(cb_id).or_default();
            if !parents.contains(&parent) {
                parents.push(parent);
            }
        }
    }
    map
}
