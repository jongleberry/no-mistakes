use crate::codebase::dependencies::graph::TsFactLookup;
use crate::playwright::config::Settings;
use crate::playwright::fsutil::VisiblePathSnapshot;
use crate::playwright::routes;
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) fn shared_playwright_routes(
    root: &Path,
    settings: &Settings,
    facts: Option<&dyn TsFactLookup>,
    snapshot: &VisiblePathSnapshot,
) -> Arc<Vec<routes::Route>> {
    let route_root =
        no_mistakes_invocation::RepoPath::resolve_os_path(root, &settings.frontend_root);
    let compute_routes = || {
        let mut routes = routes::collect_routes_from_snapshot(&route_root, snapshot);
        let virtual_routes = crate::routes::rewrites::expand_rewrites(&settings.rewrites, &routes);
        routes.extend(virtual_routes);
        routes
    };
    match facts {
        Some(facts) => facts.get_or_compute_playwright_routes(settings, &compute_routes),
        None => Arc::new(compute_routes()),
    }
}

/// Whether a visible path can be a page. It runs before there are facts to
/// share a route list through, and stops at the first page.
pub(crate) fn may_have_routes(
    root: &Path,
    settings: &Settings,
    snapshot: &VisiblePathSnapshot,
) -> bool {
    let app = no_mistakes_invocation::RepoPath::resolve_os_path(root, &settings.frontend_root);
    let has_page = |paths: &[PathBuf]| {
        !no_mistakes_playwright::routes::collect_routes(&app, paths, |_| true).is_empty()
    };
    snapshot.paths_for(&app).par_chunks(64).any(has_page)
}
