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
    let route_root =
        no_mistakes_invocation::RepoPath::resolve_os_path(root, &settings.frontend_root);
    let kit_app = crate::playwright::sveltekit::detect_app_for_frontend_root(
        root,
        &route_root,
        snapshot,
        facts,
    );
    mapped_index_with_kit(root, settings, facts, routes, snapshot, kit_app.as_ref())
}

pub(crate) fn mapped_index_with_kit(
    root: &Path,
    settings: &Settings,
    facts: Option<&dyn TsFactLookup>,
    routes: &[routes::Route],
    snapshot: &VisiblePathSnapshot,
    kit_app: Option<&crate::playwright::sveltekit::DetectedSvelteKitApp>,
) -> Arc<RouteIndex> {
    let build = || {
        Arc::new(prepare_index(
            root, settings, facts, routes, snapshot, kit_app,
        ))
    };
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
