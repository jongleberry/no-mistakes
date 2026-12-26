use super::routes_index::route_index;
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::playwright::config::Settings;
use crate::playwright::fsutil::VisiblePathSnapshot;
use crate::playwright::routes;
use no_mistakes_playwright::nextjs_redirect_destinations::mappings::Phase;
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod cache;
pub(crate) use cache::mapped_index;

/// Resolve browser paths without adding coverage requirements for aliases.
fn prepare_index(
    root: &Path,
    settings: &Settings,
    facts: Option<&dyn TsFactLookup>,
    routes: &[routes::Route],
    snapshot: &VisiblePathSnapshot,
) -> super::context::RouteIndex {
    let mut index = route_index(root, routes);
    if let Some((package, entries)) = app_mappings(root, settings, facts, snapshot) {
        let classifier = snapshot.classifier_for(root);
        let app = no_mistakes_invocation::RepoPath::resolve_os_path(root, &settings.frontend_root);
        let path = &entries.path;
        index.next_config = Some(path.clone());
        if entries.incomplete {
            let file = crate::codebase::ts_source::relative_slash_path(root, path);
            index.config_warning = Some(format!("{file}: could not resolve all Next.js redirects or rewrites. Use unconditional literal local paths."));
        }
        for (source, phase) in &entries.unresolved {
            index.mappings.insert(source.clone(), None);
            if *phase == Phase::Fallback {
                index.fallback.insert(source.clone());
            }
        }
        if entries.entries.is_empty() && entries.unresolved.is_empty() {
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
            let key = path.to_ascii_lowercase();
            if matches!(
                entries
                    .entries
                    .get(&key)
                    .map(|(_, phase)| phase)
                    .or_else(|| entries.unresolved.get(&key)),
                Some(Phase::After | Phase::Fallback)
            ) {
                index.before_rewrites.insert(path.to_owned(), page);
            }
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
            record(
                &format!(
                    "/{}",
                    crate::codebase::ts_source::relative_slash_path(&assets, path)
                ),
                false,
            );
        }
        let handlers = route_index(root, &handlers);
        let public = |url: &str| exists(&package.join("public").join(url.trim_start_matches('/')));
        for (source, (destination, phase)) in &entries.entries {
            if *phase == Phase::Fallback {
                index.fallback.insert(source.clone());
            }
            index.proven_aliases.insert(source.clone());
            let non_page = public(destination)
                || handlers.best_filesystem_match(destination)
                    > index.best_filesystem_match(destination);
            index
                .mappings
                .insert(source.clone(), (!non_page).then(|| destination.clone()));
        }
        if !index.fallback.is_empty() {
            index.fallback_handlers = Some(Box::new(handlers));
        }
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
    let app = no_mistakes_invocation::RepoPath::resolve_os_path(root, &settings.frontend_root);
    let parent = app.parent().filter(|_| app.ends_with("app"))?;
    let package = parent
        .parent()
        .filter(|path| parent.ends_with("src") && path.starts_with(root))
        .unwrap_or(parent);
    let classifier = snapshot.classifier_for(root);
    let mut configs = crate::codebase::config::NEXT_CONFIG_NAMES
        .iter()
        .map(|name| package.join(name))
        .filter(|path| {
            classifier
                .classification_for(path)
                .is_some_and(crate::codebase::ts_source::FileClassification::target_is_file)
        });
    let path = configs.next()?;
    if configs.next().is_some() {
        return None;
    }
    let entries = facts.get_ts_facts(&path)?.next_mappings.as_deref()?;
    (!entries.is_empty()).then(|| (package.to_owned(), entries))
}

pub(crate) fn retain_browser_routes(
    root: &Path,
    settings: &Settings,
    facts: Option<&dyn TsFactLookup>,
    snapshot: &VisiblePathSnapshot,
    routes: &mut Arc<Vec<routes::Route>>,
) {
    if let Some((_, entries)) = app_mappings(root, settings, facts, snapshot) {
        // Integration sources use the unfiltered page catalog. Only browser
        // coverage obligations exclude pages owned by literal redirects.
        Arc::make_mut(routes).retain(|route| {
            !matches!(
                entries.entries.get(&route.pattern.to_ascii_lowercase()),
                Some((_, Phase::Redirect))
            )
        });
    }
}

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
