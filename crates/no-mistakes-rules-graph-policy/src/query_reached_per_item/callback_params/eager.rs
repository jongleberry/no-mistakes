use super::super::{CheckFactMap, DepGraph, ResolvedCallSite};
use super::index::{EagerEdge, FileEagerParents};
use super::node_callable_key;
use no_mistakes_core::codebase::dependencies::extract::{
    CallableId, InvocationKind, ValueCall, ValueExpression,
};
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_core::fx::FxHashMap;
use std::path::Path;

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

// The graph already groups sites by file and orders each slice by offset.
// Keep every equal-offset occurrence, including callback alternatives.
pub(super) fn at_offset(
    sites: &[ResolvedCallSite],
    offset: u32,
) -> impl Iterator<Item = &ResolvedCallSite> {
    let start = sites.partition_point(|site| site.offset < offset);
    sites[start..]
        .iter()
        .take_while(move |site| site.offset == offset)
}

fn resolved_callback_targets(
    sites: &[ResolvedCallSite],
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
            for cb_site in at_offset(sites, *offset) {
                if cb_site.invocation != InvocationKind::Callback
                    || cb_site.source_callee.as_ref() != *name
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
    positions: &mut super::positions::Positions,
) -> IterCallbackInvocations {
    let mut invocations: IterCallbackInvocations = FxHashMap::default();
    let entry = file_eager.entry(file.to_path_buf()).or_default();
    let sites = graph.call_sites_in_file(file);
    for call in &ts.value_flow.calls {
        let Some((_, method)) = call.source_callee.rsplit_once('.') else {
            continue;
        };
        if !EAGER_ITERATORS.contains(&method) {
            continue;
        }
        if at_offset(sites, call.offset).any(|site| {
            !site.targets().is_empty() && site.source_callee.as_ref() == call.source_callee
        }) {
            if let Some(ValueExpression::Named { offset, .. }) = call.arguments.first() {
                positions.custom_callback(file, *offset, call);
            }
            continue;
        }
        let Some(parent) = call.context else { continue };
        let targets = resolved_callback_targets(sites, facts, file, ts, call);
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
