use super::DirectParamSite;

/// The capped-cursor page-read exemption that `CandidatePolicy::includes`
/// applies to ordinary per-item candidates, for the callback-parameter calls
/// that move a finding from a helper body to its callers. Keyset page reads
/// only exempt calls that are themselves configured sinks; those keep their
/// finding in the helper body, where the candidate policy exempts them.
pub(super) fn exempts(capped_cursor: bool, site: &DirectParamSite) -> bool {
    capped_cursor && site.capped_cursor_page_read
}
