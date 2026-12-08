use super::super::config::Sinks;
use super::super::DepGraph;
use super::DirectParamSite;
use std::collections::BTreeSet;
use std::path::PathBuf;

/// Page-read exemptions that `CandidatePolicy::includes` applies to ordinary
/// per-item candidates, for the callback-parameter calls that move a finding
/// from a helper body to its callers.
pub(super) struct PageReadExemptions {
    capped_cursor: bool,
    keyset_sinks: BTreeSet<(PathBuf, u32, String)>,
}

impl PageReadExemptions {
    pub(super) fn new(graph: &DepGraph, sinks: &Sinks<'_>, capped_cursor: bool) -> Self {
        let keyset_sinks = graph
            .resolved_call_sites()
            .iter()
            .filter(|site| sinks.match_site(site).is_some())
            .map(|site| (site.file.clone(), site.offset, site.source_callee.clone()))
            .collect();
        Self {
            capped_cursor,
            keyset_sinks,
        }
    }

    pub(super) fn exempts(&self, site: &DirectParamSite) -> bool {
        (self.capped_cursor && site.capped_cursor_page_read)
            || (site.keyset_page_read
                && self
                    .keyset_sinks
                    .contains(&(site.file.clone(), site.offset, site.callee.clone())))
    }
}
