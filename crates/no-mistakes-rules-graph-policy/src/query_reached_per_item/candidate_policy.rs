use super::{exempt, source_node, traces::SinkMap, NodeId, Options, ResolvedCallSite, Sinks};
use no_mistakes_core::codebase::dependencies::extract::PerItemCall;
use no_mistakes_core::config::v2::schema::EffectKindConfig;

pub(super) struct CandidatePolicy<'a> {
    pub sinks: &'a Sinks<'a>,
    pub options: &'a Options,
    pub effect: &'a EffectKindConfig,
    pub excluded: &'a [NodeId],
}

impl CandidatePolicy<'_> {
    pub(super) fn includes(&self, site: &ResolvedCallSite, position: &PerItemCall) -> bool {
        !((self.options.exempt_capped_cursor_page_reads && position.capped_cursor_page_read)
            || (position.keyset_page_read && self.sinks.match_site(site).is_some())
            || exempt(self.effect, &site.source_callee)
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
pub(super) fn sink_sites<'a>(
    sites: &'a [ResolvedCallSite],
    configured: &Sinks<'_>,
    effect: &EffectKindConfig,
) -> (SinkMap<'a>, Vec<NodeId>) {
    let mut sinks = SinkMap::new();
    let mut excluded = Vec::new();
    for site in sites {
        if site
            .caller
            .as_deref()
            .is_some_and(|caller| exempt(effect, caller))
        {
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
