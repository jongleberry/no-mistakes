use super::traces::{source_node, SinkMap};
use super::{exempt, CheckFactMap, DepGraph, NodeId, ResolvedCallSite, Sinks, TsFactLookup};
use crate::config::v2::schema::EffectKindConfig;
use crate::codebase::dependencies::extract::{InvocationKind, PerItemCall};
use crate::codebase::rules::path_filter::RulePathFilter;
use std::collections::BTreeMap;

/// The call sites that match an effect, by caller, and the exempted nodes.
pub(super) fn sink_sites<'a>(
    graph: &'a DepGraph,
    effect: &EffectKindConfig,
    configured: &Sinks<'_>,
    observer: Option<&crate::diagnostics::InvocationObserver>,
) -> (SinkMap<'a>, Vec<NodeId>) {
    let mut sinks = SinkMap::new();
    let mut excluded = Vec::new();
    let resolved_sites = graph.resolved_call_sites();
    if let Some(observer) = observer {
        observer.increment(super::SINK_SITES_METRIC, resolved_sites.len() as u64);
    }
    for site in resolved_sites {
        if site.caller.as_deref().is_some_and(|caller| exempt(effect, caller)) {
            excluded.push(source_node(site));
        }
        if exempt(effect, &site.source_callee) {
            excluded.extend(site.target_nodes().cloned());
        } else if let Some(transaction) = configured.match_site(site) {
            sinks
                .entry(source_node(site))
                .or_default()
                .push((site, transaction));
        }
    }
    excluded.sort();
    excluded.dedup();
    (sinks, excluded)
}

/// Effects need sink projection only when some per-item call can reach one.
pub(super) fn demanded_effects(effects: &[String], needed: bool) -> &[String] {
    if needed {
        return effects;
    }
    if let Some(observer) = crate::diagnostics::current() {
        observer.increment(super::SINK_SITES_METRIC, 0);
    }
    &[]
}

pub(super) fn select<'a>(
    graph: &'a DepGraph,
    facts: &'a CheckFactMap,
    filter: &RulePathFilter,
) -> Vec<(&'a ResolvedCallSite, &'a PerItemCall)> {
    let observer = crate::diagnostics::current();
    let validate_reachable = graph.parse_errors().next().is_some();
    let mut positions_examined = 0;
    let mut sites_examined = 0;
    let mut selected = Vec::new();
    for file in facts.graph_file_universe() {
        let Some(ts) = facts.get_ts_facts(file) else {
            continue;
        };
        if ts.per_item_calls.is_empty()
            || ts.parse_error.is_some()
            || ts.operational_error.is_some()
            || !filter.is_match(file)
        {
            continue;
        }
        let sites = graph.call_sites_in_file(file);
        let replaced = graph.replaced_callers(file);
        let mut positions = BTreeMap::new();
        for position in &ts.per_item_calls {
            if position
                .caller_id
                .zip(replaced)
                .is_some_and(|(id, set)| set.contains(&id))
            {
                continue;
            }
            if position.bounded_batch && !validate_reachable {
                continue;
            }
            positions.insert(
                (position.offset, position.caller_id, position.is_callback),
                position,
            );
        }
        if observer.is_some() {
            positions_examined += positions.len() as u64;
        }
        for ((offset, caller, callback), position) in positions {
            let start = sites.partition_point(|site| site.offset < offset);
            let count = sites[start..].partition_point(|site| site.offset == offset);
            if observer.is_some() {
                sites_examined += count as u64;
            }
            selected.extend(
                sites[start..start + count]
                    .iter()
                    .filter(|site| {
                        site.caller_id == caller
                            && (site.invocation == InvocationKind::Callback) == callback
                    })
                    .map(|site| (site, position)),
            );
        }
    }
    if let Some(observer) = observer {
        observer.increment(
            "query_reached_per_item.candidate_positions",
            positions_examined,
        );
        observer.increment("query_reached_per_item.candidate_sites", sites_examined);
    }
    selected
}
