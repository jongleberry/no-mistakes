use super::{
    source_node, BTreeSet, CheckFactMap, DepGraph, NodeId, ResolvedCallSite, Result, RULE_ID,
};
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::dependencies::graph::EdgeKind;
use std::path::PathBuf;

pub(super) fn require_sources(
    graph: &DepGraph,
    facts: &CheckFactMap,
    filter: &no_mistakes_core::codebase::rules::path_filter::RulePathFilter,
    session: Option<&AnalysisSession>,
) -> Result<()> {
    let roots: Vec<_> = facts
        .graph_file_universe()
        .iter()
        .filter(|file| filter.is_match(file))
        .map(NodeId::file)
        .collect();
    require_files(graph, roots, session)
}

pub(super) fn require_reachable<'a>(
    graph: &DepGraph,
    sites: impl IntoIterator<Item = (&'a ResolvedCallSite, Option<&'a [NodeId]>)>,
    excluded: &[NodeId],
    session: Option<&AnalysisSession>,
) -> Result<()> {
    if graph.parse_errors().next().is_none() {
        return Ok(());
    }
    let sites: Vec<_> = sites.into_iter().collect();
    let roots = sites
        .iter()
        .flat_map(|(site, args)| site.target_nodes().chain(args.iter().copied().flatten()));
    let reachable = reachable_sources(graph, roots.cloned().collect(), excluded);
    let files: BTreeSet<_> = reachable.iter().filter_map(NodeId::as_file).collect();
    let mut failed = BTreeSet::new();
    let mut gap_seeds: Vec<_> = reachable
        .iter()
        .filter(|node| {
            node.as_file()
                .is_some_and(|file| graph.parse_error(file).is_some())
        })
        .cloned()
        .collect();
    for site in files
        .into_iter()
        .flat_map(|file| graph.call_sites_in_file(file))
    {
        let caller = source_node(site);
        if reachable.contains(&caller) && record_failed_call_sources(graph, site, &mut failed) {
            gap_seeds.push(caller);
        }
    }
    let incomplete = incomplete_callers(graph, &reachable, gap_seeds);
    for (site, args) in sites {
        let direct_failure = record_failed_call_sources(graph, site, &mut failed);
        if let Some(session) = session.filter(|_| {
            let reaches_gap = |node: &NodeId| incomplete.contains(node);
            direct_failure
                || match args {
                    Some(args) => args.iter().any(reaches_gap),
                    None => site.target_nodes().any(reaches_gap),
                }
        }) {
            session.record_check_file_analysis_gap(RULE_ID, &site.file);
        }
    }
    require_files(
        graph,
        reachable
            .into_iter()
            .chain(failed.into_iter().map(NodeId::file)),
        session,
    )
}

/// Sources that the functions of a table can run.
pub(super) fn require_nodes<'a>(
    graph: &DepGraph,
    nodes: impl Iterator<Item = &'a NodeId>,
    excluded: &[NodeId],
    session: Option<&AnalysisSession>,
) -> Result<()> {
    if graph.parse_errors().next().is_none() {
        return Ok(());
    }
    let reachable = reachable_sources(graph, nodes.cloned().collect(), excluded);
    require_files(graph, reachable, session)
}

fn record_failed_call_sources(
    graph: &DepGraph,
    site: &ResolvedCallSite,
    failed: &mut BTreeSet<PathBuf>,
) -> bool {
    let mut has_failure = false;
    for source in graph.failed_call_sources(site) {
        failed.insert(source.clone());
        has_failure = true;
    }
    has_failure
}

fn incomplete_callers(
    graph: &DepGraph,
    reachable: &no_mistakes_core::fx::FxHashSet<NodeId>,
    mut pending: Vec<NodeId>,
) -> no_mistakes_core::fx::FxHashSet<NodeId> {
    let mut incomplete = no_mistakes_core::fx::FxHashSet::default();
    while let Some(node) = pending.pop() {
        if !incomplete.insert(node.clone()) {
            continue;
        }
        if let Some(edges) = graph.dependents_of_node(&node) {
            pending.extend(
                edges
                    .iter()
                    .filter(|(caller, kind)| **kind == EdgeKind::Call && reachable.contains(caller))
                    .map(|(caller, _)| caller.clone()),
            );
        }
    }
    incomplete
}

fn require_files(
    graph: &DepGraph,
    nodes: impl IntoIterator<Item = NodeId>,
    session: Option<&AnalysisSession>,
) -> Result<()> {
    let files: std::collections::BTreeSet<_> = nodes
        .into_iter()
        .filter_map(|node| node.as_file().map(ToOwned::to_owned))
        .collect();
    for file in files {
        let result: Result<()> = graph.parse_error(&file).map_or(Ok(()), |error| {
            Err(
                no_mistakes_core::codebase::check_outcome::CheckInputFailure::source(
                    file.clone(),
                    error,
                )
                .into(),
            )
        });
        if let Some(session) = session {
            session.capture_check_result(RULE_ID, result)?;
        } else {
            result?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;

fn reachable_sources(
    graph: &DepGraph,
    roots: Vec<NodeId>,
    excluded: &[NodeId],
) -> no_mistakes_core::fx::FxHashSet<NodeId> {
    let mut reached = no_mistakes_core::fx::FxHashSet::default();
    let mut pending = roots;
    while let Some(node) = pending.pop() {
        if excluded.binary_search(&node).is_ok() || !reached.insert(node.clone()) {
            continue;
        }
        if let Some(edges) = graph.dependencies_of_node(&node) {
            pending.extend(
                edges
                    .iter()
                    .filter(|(_, kind)| **kind == EdgeKind::Call)
                    .map(|(node, _)| node.clone()),
            );
        }
    }
    reached
}
