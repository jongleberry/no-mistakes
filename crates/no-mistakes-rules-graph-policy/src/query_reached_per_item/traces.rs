use no_mistakes_core::codebase::dependencies::graph::{DepGraph, NodeId, ResolvedCallSite};
use rayon::prelude::*;
use std::collections::BTreeMap;

#[cfg(not(test))]
macro_rules! legacy_reachable {
    ($($input:expr),*) => {};
}

#[cfg(test)]
#[macro_use]
#[path = "tests/legacy_traces.rs"]
mod legacy_traces;

pub(crate) fn source_node(site: &ResolvedCallSite) -> NodeId {
    site.caller.as_deref().map_or_else(
        || NodeId::file(&site.file),
        |caller| {
            site.caller_id.map_or_else(
                || NodeId::symbol(&site.file, caller),
                |id| NodeId::callable(&site.file, caller.to_string(), id),
            )
        },
    )
}
pub(crate) fn node_label(node: &NodeId) -> String {
    match node {
        NodeId::Symbol { symbol, .. } => symbol.to_string(),
        _ => "module".to_string(),
    }
}
mod model;
pub(super) use model::*;
pub(super) fn cross_file_hops(path: &[NodeId]) -> usize {
    path.windows(2)
        .filter(|pair| pair[0].as_file() != pair[1].as_file())
        .count()
}
pub(super) fn select_transitive_reach<'a>(
    site_file: &std::path::Path,
    nodes: impl Iterator<Item = &'a NodeId>,
    excluded: &[NodeId],
    reachable: &BTreeMap<NodeId, Option<Reach>>,
) -> Option<Reach> {
    nodes
        .filter(|node| excluded.binary_search(node).is_err())
        .filter_map(|node| {
            let mut reach = reachable.get(node).cloned().flatten()?;
            reach.cross_file_hops += usize::from(node.as_file() != Some(site_file));
            Some(reach)
        })
        .reduce(prefer_nontransaction)
}
pub(super) type SinkMap<'a> = BTreeMap<NodeId, Vec<(&'a ResolvedCallSite, bool)>>;
pub(super) fn reachable(
    graph: &DepGraph,
    roots: &[NodeId],
    sinks: &SinkMap<'_>,
    excluded: &[NodeId],
) -> BTreeMap<NodeId, Option<Reach>> {
    legacy_reachable!(graph, roots, sinks, excluded);
    map_sink_paths(graph, roots, sinks, excluded, |paths| {
        best_reach(paths, sinks, |_, _| true)
    })
}

// Retain the canonical node identities until the caller has checked each hop.
// The possible and proven traces share one graph search per root.
pub(super) fn map_sink_paths<T: Send>(
    graph: &DepGraph,
    roots: &[NodeId],
    sinks: &SinkMap<'_>,
    excluded: &[NodeId],
    select: impl Fn(&[(NodeId, Vec<NodeId>)]) -> T + Sync,
) -> BTreeMap<NodeId, T> {
    let sink_nodes = sinks.keys().collect::<no_mistakes_core::fx::FxHashSet<_>>();
    let excluded = excluded
        .iter()
        .collect::<no_mistakes_core::fx::FxHashSet<_>>();
    roots
        .par_iter()
        .map(|node| {
            let mut paths = Vec::new();
            if sinks.contains_key(node) {
                paths.push((node.clone(), vec![node.clone()]));
            }
            paths.extend(
                graph
                    .call_traces_to_sinks_excluding(node, &sink_nodes, &excluded)
                    .into_iter()
                    .map(|trace| (trace.target, trace.nodes)),
            );
            (node.clone(), select(&paths))
        })
        .collect()
}

pub(super) fn best_reach(
    paths: &[(NodeId, Vec<NodeId>)],
    sinks: &SinkMap<'_>,
    accept: impl Fn(&[NodeId], &ResolvedCallSite) -> bool,
) -> Option<Reach> {
    let accept = &accept;
    let values = paths
        .iter()
        .flat_map(|(target, path)| {
            sinks
                .get(target)
                .into_iter()
                .flatten()
                .filter(move |(site, _)| accept(path, site))
                .map(move |(site, transaction)| {
                    let mut labels = path.iter().map(node_label).collect::<Vec<_>>();
                    labels.push(site.source_callee.to_string());
                    Reach {
                        path: labels,
                        cross_file_hops: cross_file_hops(path),
                        transaction: *transaction,
                    }
                })
        })
        .collect::<Vec<_>>();
    // Only-transaction classification examines all reached sinks,
    // not just whichever shortest trace happens to win a tie.
    let only_transaction = !values.is_empty() && values.iter().all(|value| value.transaction);
    shortest(values.into_iter()).map(|mut value| {
        value.transaction = only_transaction;
        value
    })
}
