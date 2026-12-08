use super::{CheckFactMap, NodeId, ResolvedCallSite, TsFactLookup};
use crate::codebase::dependencies::extract::{CallableId, ValueExpression};
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::fx::FxHashMap;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod effect_index;
mod emit;
mod index;
mod propagate;
mod resolve;

pub(super) use emit::{emit_findings, EmitContext};

pub(super) struct DirectParamSite {
    pub file: PathBuf,
    pub offset: u32,
    pub owner: CallableId,
    pub param_idx: usize,
    pub callee: String,
}

pub(super) struct PerItemParamIndex {
    direct_params: Vec<DirectParamSite>,
    file_params: index::FileParamTargets,
    param_defaults: BTreeMap<(PathBuf, CallableId, usize), ValueExpression>,
    callers_by_target: BTreeMap<(PathBuf, CallableId), Vec<PathBuf>>,
    file_call_indices: BTreeMap<PathBuf, FxHashMap<(u32, String), usize>>,
    file_eager: index::FileEagerParents,
}

pub(super) struct EffectParamIndex<'a> {
    shared: &'a PerItemParamIndex,
    params: BTreeMap<(PathBuf, CallableId), BTreeSet<usize>>,
    param_call_sites: BTreeMap<(PathBuf, u32, String), CallableId>,
}

pub(super) struct CallbackArgCandidate<'a> {
    pub site: &'a ResolvedCallSite,
    pub arg_nodes: Vec<NodeId>,
    pub direct_sink: Option<(String, bool)>,
}

#[derive(Default)]
pub(super) struct ArgOutcome {
    pub arg_nodes: Vec<NodeId>,
    pub direct_sink: Option<(String, bool)>,
}

impl ArgOutcome {
    pub(super) fn push_node(&mut self, excluded: &[NodeId], node: NodeId) {
        if excluded.binary_search(&node).is_err() {
            self.arg_nodes.push(node);
        }
    }

    pub(super) fn merge_direct(&mut self, name: &str, transaction: bool) {
        match &self.direct_sink {
            Some((_, existing_tx)) if !*existing_tx => {}
            _ => self.direct_sink = Some((name.to_string(), transaction)),
        }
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

pub(super) fn find_local_callable(
    ts: &TsFileFacts,
    name: &str,
    scope: Option<usize>,
) -> Option<CallableId> {
    let mut current = scope;
    while let Some(id) = current {
        if let Some((_, _, cb_id)) = ts
            .callable_bindings
            .iter()
            .find(|(binding_scope, binding_name, _)| *binding_scope == id && binding_name == name)
        {
            return Some(*cb_id);
        }
        current = ts
            .lexical_scope_parents
            .iter()
            .find(|(child, _)| *child == id)
            .and_then(|(_, parent)| *parent);
    }
    None
}

pub(super) fn local_callable_node(
    ts: &TsFileFacts,
    file: &Path,
    cb_id: CallableId,
) -> Option<NodeId> {
    let scope = ts
        .callable_scope_ids
        .iter()
        .find(|(id, _)| *id == cb_id)
        .map(|(_, scope)| scope.as_str())?;
    Some(NodeId::callable(file, scope, cb_id))
}

pub(super) fn direct_param_at(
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
    propagate::caller_executes_within(position.caller_id, owner, eager).then_some((owner, idx))
}

pub(super) fn exact_local_callable(
    ts: &TsFileFacts,
    name: &str,
    scope: usize,
) -> Option<CallableId> {
    ts.callable_bindings
        .iter()
        .find(|(binding_scope, binding_name, _)| *binding_scope == scope && binding_name == name)
        .map(|(_, _, cb_id)| *cb_id)
}

pub(super) fn named_iter_callbacks(ts: &TsFileFacts) -> crate::fx::FxHashSet<CallableId> {
    ts.per_item_calls
        .iter()
        .filter(|pos| pos.is_callback)
        .filter_map(|pos| {
            let fc = ts.function_calls.iter().find(|call| {
                call.offset == pos.offset && call.is_callback && call.callee == pos.callee
            })?;
            let scope = fc.callee_binding_scope?;
            let cb_id = exact_local_callable(ts, &pos.callee, scope)?;
            (!ts.value_flow.generator_callables.contains(&cb_id)).then_some(cb_id)
        })
        .collect()
}
