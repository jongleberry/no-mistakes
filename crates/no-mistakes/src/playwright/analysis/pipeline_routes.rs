use super::routes_index::route_index;
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::playwright::config::Settings;
use crate::playwright::fsutil::VisiblePathSnapshot;
use crate::playwright::routes;
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod cache;
pub(crate) use cache::{mapped_index, mapped_index_with_kit};

/// Resolve browser paths without adding coverage requirements for aliases.
fn prepare_index(
    root: &Path,
    settings: &Settings,
    facts: Option<&dyn TsFactLookup>,
    routes: &[routes::Route],
    snapshot: &VisiblePathSnapshot,
    kit_app: Option<&crate::playwright::sveltekit::DetectedSvelteKitApp>,
) -> super::context::RouteIndex {
    if let Some(kit) = kit_app {
        let mut index = route_index(root, routes);
        if let Some(cfg_path) = &kit.config_path {
            index.next_config = Some(cfg_path.clone());
            let rel = crate::codebase::ts_source::relative_slash_path(root, cfg_path);
            index.config_warning = kit.config.warning_summary(&rel);
        }
        match kit.config.effective_base_path() {
            no_mistakes_playwright::sveltekit::ConfigValue::Known(base) => {
                index.aliases.mount = base;
            }
            no_mistakes_playwright::sveltekit::ConfigValue::Unreadable(_) => {
                index.sveltekit_base_unreadable = true;
            }
            no_mistakes_playwright::sveltekit::ConfigValue::Absent => {}
        }
        return index;
    }
    let mut index = super::mount::route_index(root, settings, facts, snapshot, routes);
    if let Some((package, entries)) = app_mappings(root, settings, facts, snapshot) {
        let classifier = snapshot.classifier_for(root);
        let app = no_mistakes_invocation::RepoPath::resolve_os_path(root, &settings.frontend_root);
        let path = &entries.path;
        index.next_config = Some(path.clone());
        if entries.incomplete {
            let file = crate::codebase::ts_source::relative_slash_path(root, path);
            index.config_warning = Some(format!("{file}: could not resolve all Next.js redirects or rewrites. Export a plain config object and return route arrays directly from redirects() and rewrites(). Use literal local source and destination paths. For conditional or external routes, run the affected specs explicitly."));
        }
        index.aliases = entries.clone();
        if !entries.has_rules() && entries.mount.is_empty() {
            return index;
        }
        let exists = |file: &Path| {
            classifier
                .classification_for(file)
                .is_some_and(crate::codebase::ts_source::FileClassification::target_is_file)
        };
        let handlers = no_mistakes_playwright::routes::collect_by_stem(
            &app,
            &snapshot.paths_for(&app),
            "route",
            exists,
        );
        // Custom routes ignore case. Filesystem matches before array
        // rewrites still require the exact spelling of the requested URL.
        let mut record = |path: &str, page| {
            index.before_rewrites.insert(path.to_owned(), page);
        };
        for page in index
            .root
            .iter()
            .chain(index.literal_first.values().flatten())
        {
            record(&page.pattern, true);
        }
        for handler in &handlers {
            record(&handler.pattern, false);
        }
        let assets = package.join("public");
        for path in snapshot
            .paths_for(&assets)
            .iter()
            .filter(|path| exists(path))
        {
            let url = format!(
                "/{}",
                crate::codebase::ts_source::relative_slash_path(&assets, path)
            );
            record(&url, false);
            index.public_files.insert(url);
        }
        index.handlers = Some(Box::new(route_index(root, &handlers)));
    }
    index
}

fn app_mappings<'a>(
    root: &Path,
    settings: &Settings,
    facts: Option<&'a dyn TsFactLookup>,
    snapshot: &VisiblePathSnapshot,
) -> Option<(
    PathBuf,
    &'a no_mistakes_playwright::nextjs_redirect_destinations::mappings::Mappings,
)> {
    let facts = facts.filter(|_| settings.rewrites.is_empty())?;
    let (package, path) = super::mount::app_config(root, settings, snapshot)?;
    let entries = facts.get_ts_facts(&path)?.next_mappings.as_deref()?;
    (!entries.is_empty()).then_some((package, entries))
}

pub(crate) fn shared_playwright_routes(
    root: &Path,
    settings: &Settings,
    facts: Option<&dyn TsFactLookup>,
    snapshot: &VisiblePathSnapshot,
) -> Arc<Vec<routes::Route>> {
    let route_root =
        no_mistakes_invocation::RepoPath::resolve_os_path(root, &settings.frontend_root);
    let kit_app = crate::playwright::sveltekit::detect_app_for_frontend_root(
        root,
        &route_root,
        snapshot,
        facts,
    );
    shared_playwright_routes_with_kit(root, settings, facts, snapshot, kit_app.as_ref())
}

pub(crate) fn shared_playwright_routes_with_kit(
    root: &Path,
    settings: &Settings,
    facts: Option<&dyn TsFactLookup>,
    snapshot: &VisiblePathSnapshot,
    kit_app: Option<&crate::playwright::sveltekit::DetectedSvelteKitApp>,
) -> Arc<Vec<routes::Route>> {
    let route_root =
        no_mistakes_invocation::RepoPath::resolve_os_path(root, &settings.frontend_root);
    let compute_routes = || {
        let mut routes = if let Some(kit) = kit_app {
            let paths = snapshot.paths_for(&kit.routes_dir);
            let classifier = snapshot.classifier_for(&kit.routes_dir);
            no_mistakes_playwright::sveltekit::collect_routes(
                &kit.routes_dir,
                &kit.config,
                &paths,
                |file| {
                    classifier
                        .classification_for(file)
                        .is_some_and(crate::codebase::ts_source::FileClassification::target_is_file)
                },
            )
        } else {
            routes::collect_routes_from_snapshot(&route_root, snapshot)
        };
        let virtual_routes = crate::routes::rewrites::expand_rewrites(&settings.rewrites, &routes);
        routes.extend(virtual_routes);
        routes
    };
    match facts {
        Some(facts) => facts.get_or_compute_playwright_routes(settings, &compute_routes),
        None => Arc::new(compute_routes()),
    }
}

/// Whether a visible path can be a route (Next.js page or SvelteKit route).
/// Runs before there are facts to share a route list through, stops at the
/// first Next.js page, and counts unreadable SvelteKit routes as possible.
pub(crate) fn may_have_routes(
    root: &Path,
    settings: &Settings,
    snapshot: &VisiblePathSnapshot,
) -> bool {
    let app = no_mistakes_invocation::RepoPath::resolve_os_path(root, &settings.frontend_root);
    if let Some(kit) =
        crate::playwright::sveltekit::detect_app_for_frontend_root(root, &app, snapshot, None)
    {
        if kit.routes_unreadable {
            return true;
        }
        let paths = snapshot.paths_for(&kit.routes_dir);
        return !no_mistakes_playwright::sveltekit::collect_routes(
            &kit.routes_dir,
            &kit.config,
            &paths,
            |_| true,
        )
        .is_empty();
    }
    let has_page = |paths: &[PathBuf]| {
        !no_mistakes_playwright::routes::collect_routes(&app, paths, |_| true).is_empty()
    };
    snapshot.paths_for(&app).par_chunks(64).any(has_page)
}
