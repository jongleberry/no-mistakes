use super::super::prerequisites::callers_of;
use super::{emit, exempt, source_node, EffectCheck, NodeId, Pending, SinkMap};
use no_mistakes_core::fx::FxHashMap;

// A missing return edge can erase the entire component. Walk backwards from
// both endpoints so unrelated parse errors and query-free callers stay quiet.
pub(super) fn report(
    ctx: &EffectCheck<'_>,
    kind: &str,
    sinks: &SinkMap<'_>,
    excluded: &[NodeId],
    sccs: &FxHashMap<NodeId, usize>,
    findings: &mut Vec<Pending>,
) {
    let graph = ctx.graph;
    if sinks.is_empty() || graph.parse_errors().next().is_none() {
        return;
    }
    let effect = &ctx.config.effects[kind];
    let include = |node: &NodeId| excluded.binary_search(node).is_err();
    let failed = graph
        .failed_call_sites()
        .filter(|site| !exempt(effect, &site.source_callee))
        .map(source_node)
        .chain(graph.parse_errors().map(|(file, _)| NodeId::file(file)))
        .collect();
    let incomplete = callers_of(graph, failed, include);
    let queries = callers_of(graph, sinks.keys().cloned().collect(), include);
    for site in graph.resolved_call_sites() {
        if site.caller_id.is_none()
            || site.line == 0
            || !ctx.filter.is_match(&site.file)
            || graph.skips_all_binding_calls(site)
            || exempt(effect, &site.source_callee)
        {
            continue;
        }
        let caller = source_node(site);
        if sccs.contains_key(&caller)
            || !queries.contains(&caller)
            || !(graph.failed_call_sources(site).next().is_some()
                || site.target_nodes().any(|node| incomplete.contains(node)))
        {
            continue;
        }
        let detail = "a reachable source failed to parse and may hide a recursive call";
        emit::emit_uncertain(ctx, site, format!(
            "recursion is unanalyzable: the caller reaches a configured effect sink, and {detail} through `{}`. Fix the parse error to check for repeated queries", site.source_callee
        ), detail, findings);
    }
}
