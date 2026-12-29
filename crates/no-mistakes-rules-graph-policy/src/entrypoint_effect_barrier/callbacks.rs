use super::config::Selection;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::extract::{CallableId, ValueExpression};
use no_mistakes_core::codebase::dependencies::graph::{CallEdgeExclusions, DepGraph, NodeId};
use no_mistakes_core::codebase::rules::query_reached_per_item::traces::source_node;
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_core::fx::FxHashSet;
use std::path::PathBuf;

type CallbackKey = (PathBuf, CallableId);

pub(super) fn barrier_callback_edges(
    graph: &DepGraph,
    facts: &CheckFactMap,
    selection: &Selection,
) -> CallEdgeExclusions {
    let barrier_callbacks = barrier_only_callbacks(graph, facts, selection);
    let mut edges = CallEdgeExclusions::default();
    for site in graph.resolved_call_sites() {
        if site.invocation
            != no_mistakes_core::codebase::dependencies::extract::InvocationKind::Callback
        {
            continue;
        }
        for target in site.target_nodes() {
            if callback_key(target)
                .is_some_and(|key| barrier_callbacks.contains(&(source_node(site), key)))
            {
                edges
                    .entry(source_node(site))
                    .or_default()
                    .insert(target.clone());
            }
        }
    }
    // Traversal coalesces calls by node pair. A direct invocation from the
    // same caller keeps that pair reachable regardless of call order.
    for site in graph.resolved_call_sites() {
        if site.invocation
            == no_mistakes_core::codebase::dependencies::extract::InvocationKind::Callback
        {
            continue;
        }
        if let Some(targets) = edges.get_mut(&source_node(site)) {
            for target in site.target_nodes() {
                targets.remove(target);
            }
        }
    }
    edges
}

fn barrier_only_callbacks(
    graph: &DepGraph,
    facts: &CheckFactMap,
    selection: &Selection,
) -> FxHashSet<(NodeId, CallbackKey)> {
    let mut calls_by_offset = no_mistakes_core::fx::fx_map();
    for file in facts.ts.keys() {
        let Some(file_facts) = facts.ts.get(file) else {
            continue;
        };
        let per_file: &mut no_mistakes_core::fx::FxHashMap<u32, Vec<_>> =
            calls_by_offset.entry(file.clone()).or_default();
        for call in &file_facts.ts.value_flow.calls {
            per_file.entry(call.offset).or_default().push(call);
        }
    }
    let mut barrier = FxHashSet::default();
    let mut other = FxHashSet::default();
    for site in graph.resolved_call_sites() {
        let Some(file_facts) = facts.ts.get(&site.file) else {
            continue;
        };
        let mut callbacks = FxHashSet::default();
        for call in calls_by_offset
            .get(&site.file)
            .and_then(|per_file| per_file.get(&site.offset))
            .into_iter()
            .flatten()
        {
            for value in call.arguments.iter() {
                collect_callables(value, &file_facts.ts, &mut callbacks, 0);
            }
        }
        if callbacks.is_empty() {
            continue;
        }
        // A different caller can pass the same loader to an ordinary function.
        let keys = callbacks
            .into_iter()
            .map(|id| (source_node(site), (site.file.clone(), id)))
            .collect::<Vec<_>>();
        if site
            .target_nodes()
            .any(|node| selection.barrier_nodes.binary_search(node).is_ok())
        {
            barrier.extend(keys);
        } else {
            other.extend(keys);
        }
    }
    barrier
        .into_iter()
        .filter(|key| !other.contains(key))
        .collect()
}

fn collect_callables(
    value: &ValueExpression,
    facts: &TsFileFacts,
    out: &mut FxHashSet<CallableId>,
    depth: usize,
) {
    if depth > 8 {
        return;
    }
    let collect = |value: &ValueExpression, out: &mut FxHashSet<CallableId>| {
        collect_callables(value, facts, out, depth + 1);
    };
    match value {
        ValueExpression::Callable(id) => {
            out.insert(*id);
        }
        ValueExpression::Named { scope, name, .. } => {
            let ordinary = scope.and_then(|scope| {
                facts
                    .value_flow
                    .bindings
                    .iter()
                    .filter(|binding| binding.scope == scope && binding.name == *name)
                    .max_by_key(|binding| binding.declared_at)
                    .map(|binding| &binding.value)
            });
            if let Some(value) = ordinary.or_else(|| {
                scope
                    .and_then(|scope| facts.value_flow.callbacks.bindings.get(&scope))
                    .and_then(|bindings| bindings.get(name))
            }) {
                collect(value, out);
            }
        }
        ValueExpression::Derived(values) => values.iter().for_each(|value| collect(value, out)),
        ValueExpression::Awaited(value)
        | ValueExpression::Member(value, _)
        | ValueExpression::OpaqueMember(value) => collect(value, out),
        ValueExpression::Object(values, _) => {
            values.values().for_each(|value| collect(value, out));
        }
        ValueExpression::OpenObject(values, spreads, computed) => values
            .values()
            .chain(spreads.iter())
            .chain(computed.iter())
            .for_each(|value| collect(value, out)),
        ValueExpression::Array(values) => values.values().for_each(|value| collect(value, out)),
        ValueExpression::Nullish(left, right)
        | ValueExpression::Default(left, right)
        | ValueExpression::Either(left, right)
        | ValueExpression::ShortCircuit(_, left, right) => {
            collect(left, out);
            collect(right, out);
        }
        _ => {}
    }
}

fn callback_key(node: &NodeId) -> Option<CallbackKey> {
    match node {
        NodeId::Symbol {
            file,
            callable_id: Some(id),
            ..
        } => Some((file.as_ref().to_path_buf(), *id)),
        _ => None,
    }
}
