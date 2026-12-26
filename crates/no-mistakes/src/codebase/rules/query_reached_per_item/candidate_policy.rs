use super::{
    source_node, traces::SinkMap, DepGraph, NoMistakesConfig, NodeId, Options, ResolvedCallSite,
    Sinks,
};
use crate::codebase::dependencies::extract::PerItemCall;

pub(super) struct CandidatePolicy<'a> {
    pub sinks: &'a Sinks<'a>,
    pub options: &'a Options,
    pub excluded: &'a [NodeId],
}

impl CandidatePolicy<'_> {
    pub(super) fn includes(&self, site: &ResolvedCallSite, position: &PerItemCall) -> bool {
        !((self.options.exempt_capped_cursor_page_reads && position.capped_cursor_page_read)
            || (position.keyset_page_read && self.sinks.match_site(site).is_some())
            || self.sinks.exempt(&site.source_callee)
            || self.excluded.binary_search(&source_node(site)).is_ok()
            || (!site.targets().is_empty()
                && site.targets().all(|candidate| {
                    candidate
                        .node
                        .is_some_and(|node| self.excluded.binary_search(node).is_ok())
                })))
    }
}

/// Callers of a configured sink, and the sorted nodes that `batchFunctions` exempts.
pub(super) struct EffectSites<'cfg, 'site> {
    pub kind: &'cfg str,
    pub configured_sinks: Sinks<'cfg>,
    pub sinks: SinkMap<'site>,
    pub excluded: Vec<NodeId>,
}

/// Scan in pairs to reuse loaded call sites while bounding the number of live sink maps.
pub(super) fn sink_sites<'a>(
    graph: &'a DepGraph,
    config: &'a NoMistakesConfig,
    kinds: &'a [String],
) -> impl Iterator<Item = EffectSites<'a, 'a>> {
    kinds.chunks(2).flat_map(move |batch| {
        let sites = graph.resolved_call_sites();
        if let Some(observer) = crate::diagnostics::current() {
            observer.increment(super::SINK_SITES_METRIC, sites.len() as u64);
        }
        scan(sites, graph, config, batch)
    })
}

fn scan<'cfg, 'site>(
    sites: &'site [ResolvedCallSite],
    graph: &DepGraph,
    config: &'cfg NoMistakesConfig,
    kinds: &'cfg [String],
) -> Vec<EffectSites<'cfg, 'site>> {
    let mut projections: Vec<_> = kinds
        .iter()
        .map(|kind| EffectSites {
            kind,
            configured_sinks: Sinks::new(&config.effects[kind], graph),
            sinks: SinkMap::new(),
            excluded: Vec::new(),
        })
        .collect();
    for site in sites {
        for projection in &mut projections {
            let configured = &projection.configured_sinks;
            if site
                .caller
                .as_deref()
                .is_some_and(|caller| configured.exempt(caller))
            {
                projection.excluded.push(source_node(site));
            }
            if configured.exempt(&site.source_callee) {
                projection.excluded.extend(site.target_nodes().cloned());
            } else if let Some(transaction) = configured.match_site(site) {
                projection
                    .sinks
                    .entry(source_node(site))
                    .or_default()
                    .push((site, transaction));
            }
        }
    }
    for projection in &mut projections {
        projection.excluded.sort();
        projection.excluded.dedup();
    }
    projections
}
