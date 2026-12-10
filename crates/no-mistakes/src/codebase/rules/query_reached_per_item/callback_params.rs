use super::{CheckFactMap, NodeId, ResolvedCallSite, TsFactLookup};
use crate::codebase::dependencies::extract::{CallableId, ValueExpression};
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::fx::FxHashMap;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod arguments;
mod eager;
mod effect_index;
mod emit;
mod forward;
mod index;
mod page_reads;
mod propagate;
mod resolve;
mod resolve_member;

pub(super) use emit::{emit_findings, EmitContext};

pub(super) struct DirectParamSite {
    pub file: PathBuf,
    pub offset: u32,
    pub caller_id: Option<CallableId>,
    pub iter_site: Option<(u32, String)>,
    pub owner: CallableId,
    pub param_idx: usize,
    pub callee: String,
    pub capped_cursor_page_read: bool,
}

pub(super) struct PerItemParamIndex {
    direct_params: Vec<DirectParamSite>,
    file_params: index::FileParamTargets,
    param_defaults: BTreeMap<(PathBuf, CallableId, usize), ValueExpression>,
    callers_by_target: BTreeMap<(PathBuf, CallableId), Vec<PathBuf>>,
    file_call_indices: BTreeMap<PathBuf, FxHashMap<(u32, String), usize>>,
    file_eager: index::FileEagerParents,
    mutated_exported_objects: BTreeSet<(PathBuf, String)>,
}

pub(super) struct EffectParamIndex<'a> {
    shared: &'a PerItemParamIndex,
    params: ParamIndices,
    incomplete_params: ParamIndices,
    param_call_sites: BTreeMap<(PathBuf, u32, String), CallableId>,
}

type ParamIndices = BTreeMap<(PathBuf, CallableId), BTreeSet<usize>>;

pub(super) struct CallbackArgCandidate<'a> {
    pub site: &'a ResolvedCallSite,
    pub known: ArgOutcome,
    pub incomplete: ArgOutcome,
}

#[derive(Default)]
pub(super) struct ArgOutcome {
    pub arg_nodes: Vec<NodeId>,
    pub direct_sink: Option<(String, bool)>,
}

impl ArgOutcome {
    fn has_targets(&self) -> bool {
        self.direct_sink.is_some() || !self.arg_nodes.is_empty()
    }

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

pub(super) fn local_callable_node(
    ts: &TsFileFacts,
    file: &Path,
    cb_id: CallableId,
) -> Option<NodeId> {
    let scope = ts
        .callable_scope_ids
        .iter()
        .filter(|(id, _)| *id == cb_id)
        .max_by_key(|(_, scope)| (scope.len(), scope.as_str()))
        .map(|(_, scope)| scope.as_str())?;
    Some(NodeId::callable(file, scope, cb_id))
}

pub(super) fn direct_param_at(
    ts: &TsFileFacts,
    param_map: &FxHashMap<(usize, String), (CallableId, usize)>,
    calls: &FxHashMap<(u32, String), usize>,
    position: &crate::codebase::dependencies::extract::PerItemCall,
) -> Option<(CallableId, usize)> {
    if !position.is_callback {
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
        param_map.get(&(*scope, name.clone())).copied()
    } else {
        let fc = ts.function_calls.iter().find(|call| {
            call.offset == position.offset && call.is_callback && call.callee == position.callee
        })?;
        let scope = fc.callee_binding_scope?;
        param_map.get(&(scope, position.callee.clone())).copied()
    }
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

pub(super) fn is_reassigned_local(ts: &TsFileFacts, name: &str, scope: usize) -> bool {
    if ts
        .value_flow
        .bindings
        .iter()
        .any(|b| b.scope == scope && b.name == name && b.invalidated_at.is_some())
    {
        return true;
    }
    let declared_at = ts
        .callable_binding_declared_at
        .iter()
        .find(|(s, n, _)| *s == scope && n == name)
        .map(|(_, _, at)| *at)
        .or_else(|| {
            ts.value_flow
                .bindings
                .iter()
                .find(|b| b.scope == scope && b.name == name)
                .map(|b| b.declared_at)
        });
    ts.value_flow.identifier_writes.iter().any(|w| {
        w.scope == scope
            && w.name == name
            && w.members.is_empty()
            && declared_at.is_none_or(|d| w.at > d)
    })
}

#[cfg(test)]
#[path = "callback_params_tests.rs"]
mod tests;
