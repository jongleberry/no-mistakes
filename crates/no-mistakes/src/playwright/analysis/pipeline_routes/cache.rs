use super::{prepare_index, routes, Arc, Path, Settings, TsFactLookup, VisiblePathSnapshot};
use crate::playwright::analysis::context::RouteIndex;

/// Selectors, coverage and test planning share one index for the app's
/// prepared pages. A selector-only lookup can pass an empty slice without
/// having requested pages. It must not populate the cache for later visits.
pub(crate) fn mapped_index(
    root: &Path,
    settings: &Settings,
    facts: Option<&dyn TsFactLookup>,
    routes: &[routes::Route],
    snapshot: &VisiblePathSnapshot,
) -> Arc<RouteIndex> {
    let build = || Arc::new(prepare_index(root, settings, facts, routes, snapshot));
    let Some(scan) = facts.and_then(|facts| facts.playwright_route_scan(settings)) else {
        return build();
    };
    if scan
        .pages
        .get()
        .is_some_and(|pages| std::ptr::eq(pages.as_slice(), routes))
    {
        return scan.mapped.get_or_init(build).clone();
    }
    if routes.is_empty() {
        return Arc::default();
    }
    build()
}
