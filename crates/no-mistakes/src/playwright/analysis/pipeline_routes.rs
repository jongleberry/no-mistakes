use crate::codebase::dependencies::graph::TsFactLookup;
use crate::playwright::config::Settings;
use crate::playwright::fsutil::VisiblePathSnapshot;
use crate::playwright::routes;
use std::path::Path;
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
