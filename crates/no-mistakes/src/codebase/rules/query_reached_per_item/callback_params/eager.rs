use super::super::{CheckFactMap, DepGraph};
use super::index::{EagerEdge, FileEagerParents};
use super::node_callable_key;
use crate::codebase::dependencies::extract::{
    CallableId, InvocationKind, ValueCall, ValueExpression,
};
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::fx::FxHashMap;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const EAGER_ITERATORS: &[&str] = &[
    "map", "flatMap", "forEach", "filter", "some", "every", "reduce", "find",
];

pub(super) type IterCallbackInvocations = FxHashMap<CallableId, Vec<(CallableId, (u32, String))>>;

pub(super) fn push_eager_edge(
    map: &mut FxHashMap<CallableId, Vec<EagerEdge>>,
    child: CallableId,
    edge: EagerEdge,
) {
    let parents = map.entry(child).or_default();
    if !parents.contains(&edge) {
        parents.push(edge);
    }
}

fn resolved_callback_targets(
    graph: &DepGraph,
    facts: &CheckFactMap,
    file: &Path,
    ts: &TsFileFacts,
    call: &ValueCall,
) -> Vec<CallableId> {
    match call.arguments.first() {
        Some(ValueExpression::Callable(id)) => {
            if ts.value_flow.generator_callables.contains(id) {
                Vec::new()
            } else {
                vec![*id]
            }
        }
        Some(ValueExpression::Named { name, offset, .. }) => {
            let mut out = Vec::new();
            for cb_site in graph.call_sites_in_file(file) {
                if cb_site.offset != *offset
                    || cb_site.invocation != InvocationKind::Callback
                    || cb_site.source_callee != *name
                {
                    continue;
                }
                for target in cb_site.target_nodes() {
                    let Some((target_file, cb_id)) = node_callable_key(facts, target) else {
                        continue;
                    };
                    if target_file == file
                        && !ts.value_flow.generator_callables.contains(&cb_id)
                        && !out.contains(&cb_id)
                    {
                        out.push(cb_id);
                    }
                }
            }
            out
        }
        _ => Vec::new(),
    }
}

pub(super) fn collect_file_iterators(
    graph: &DepGraph,
    facts: &CheckFactMap,
    file_eager: &mut FileEagerParents,
    file: &Path,
    ts: &TsFileFacts,
    positions: &mut super::repetition::Positions,
    resolved_custom_methods: &BTreeSet<(PathBuf, u32, String)>,
) -> IterCallbackInvocations {
    let mut invocations: IterCallbackInvocations = FxHashMap::default();
    let entry = file_eager.entry(file.to_path_buf()).or_default();
    for call in &ts.value_flow.calls {
        let Some((_, method)) = call.source_callee.rsplit_once('.') else {
            continue;
        };
        if !EAGER_ITERATORS.contains(&method) {
            continue;
        }
        if resolved_custom_methods.contains(&(
            file.to_path_buf(),
            call.offset,
            call.source_callee.clone(),
        )) {
            if let Some(ValueExpression::Named { offset, .. }) = call.arguments.first() {
                positions.remove_callback(file, *offset, call.context);
            }
            continue;
        }
        let Some(parent) = call.context else { continue };
        let targets = resolved_callback_targets(graph, facts, file, ts, call);
        if targets.is_empty() {
            continue;
        }
        let site_ref = (call.offset, call.source_callee.clone());
        let is_named = matches!(call.arguments.first(), Some(ValueExpression::Named { .. }));
        for cb_id in targets {
            push_eager_edge(entry, cb_id, (parent, Some(site_ref.clone())));
            if is_named {
                let list = invocations.entry(cb_id).or_default();
                let item = (parent, site_ref.clone());
                if !list.contains(&item) {
                    list.push(item);
                }
            }
        }
    }
    invocations
}
