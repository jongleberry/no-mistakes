use super::{CheckFactMap, NodeId, ResolvedCallSite, TsFactLookup};
use no_mistakes_core::codebase::dependencies::extract::{CallableId, ValueExpression};
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_core::fx::FxHashMap;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod arguments;
mod defaults;
mod eager;
mod effect_index;
mod emit;
mod export_lookup;
mod forward;
mod index;
mod page_reads;
mod positions;
mod promise_init;
mod propagate;
mod repetition;
mod resolve;
mod resolve_awaited;
mod resolve_import;
mod resolve_member;
mod resolve_member_import;
mod resolve_receiver;
mod spreads;
mod tables;
mod value_proof;

pub(super) use super::accounting::account_downstream;
use arguments::ArgOutcome;
pub(super) use emit::{emit_findings, EmitContext};
pub(super) use resolve_import::{known_imports, CallbackSinks};
pub(super) use tables::{emit_table_calls, select_table_calls, Receivers, TableCalls, TableScope};
use value_proof::exact_local_callable;

pub(super) struct DirectParamSite {
    pub file: PathBuf,
    pub offset: u32,
    pub line: u32,
    pub caller_id: Option<CallableId>,
    pub iter_site: Option<(u32, String)>,
    pub owner: CallableId,
    pub param_idx: usize,
    pub callee: String,
    pub capped_cursor_page_read: bool,
}

pub(super) struct PerItemParamIndex {
    positions: positions::Positions,
    direct_params: Vec<DirectParamSite>,
    file_params: index::FileParamTargets,
    param_defaults: BTreeMap<(PathBuf, CallableId, usize), ValueExpression>,
    callers_by_target: CallersByTarget,
    file_call_indices: BTreeMap<PathBuf, FxHashMap<(u32, String), usize>>,
    promise_overrides: promise_init::PromiseOverrideIndex,
    file_eager: index::FileEagerParents,
    mutated_exports: resolve_member::MutatedExports,
}

// Ordinals refer to the same immutable resolved-call slice used to build the index.
type CallersByTarget = BTreeMap<(PathBuf, CallableId), Vec<usize>>;

pub(super) struct EffectParamIndex<'a> {
    sites: &'a [ResolvedCallSite],
    repetition: repetition::Repetition<'a>,
    shared: &'a PerItemParamIndex,
    params: ParamIndices,
    incomplete_params: ParamIndices,
    param_call_sites: BTreeMap<(PathBuf, u32, String), CallableId>,
    proven_params: ProvenParams,
    foreign_proven_params: ForeignProvenParams,
}

// A shorter single-use path must never mask an independently repeated path.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Route {
    // Failed calls have no known invocation.
    origin: Option<usize>,
    repeated: bool,
}
type Routes = BTreeMap<Route, Vec<String>>;
type ParamIndices = BTreeMap<(PathBuf, CallableId), BTreeMap<usize, Routes>>;
type ProvenParams = BTreeMap<(PathBuf, CallableId, usize), (String, bool)>;
type ForeignProvenParams = BTreeSet<(PathBuf, CallableId, usize)>;

#[derive(Default)]
pub(super) struct ProofParams {
    current: ProvenParams,
    foreign: ForeignProvenParams,
}

pub(super) struct CallbackArgCandidate<'a> {
    pub site: &'a ResolvedCallSite,
    pub known: ArgOutcome,
    callee_parameter: bool,
    uncertain: bool,
    routes: Routes,
    repeated: bool,
    pub incomplete: ArgOutcome,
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
    position: &no_mistakes_core::codebase::dependencies::extract::PerItemCall,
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
        let fc = ts.function_calls().iter().find(|call| {
            call.offset == position.offset && call.is_callback && call.callee == position.callee
        })?;
        let scope = fc.callee_binding_scope?;
        param_map.get(&(scope, position.callee.clone())).copied()
    }
}

pub(super) fn is_reassigned_local(ts: &TsFileFacts, name: &str, scope: usize) -> bool {
    tables::is_reassigned_binding(ts, name, scope, true)
}

#[cfg(test)]
mod tests;
