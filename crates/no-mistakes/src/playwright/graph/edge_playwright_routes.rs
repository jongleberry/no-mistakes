use crate::codebase::analysis_session::PathInterner;
use crate::codebase::check_facts::PlaywrightOccurrenceKey;
use crate::codebase::dependencies::graph::{Edge, EdgeKind, NodeId, TsFactLookup};
use crate::codebase::playwright_hooks::{PlaywrightGraphScope, PlaywrightRouteEdges};
use crate::codebase::ts_source::VisiblePathSnapshot;
use crate::playwright::analysis::{pipeline_routes, test_file, types::Edge as PlaywrightEdge};
use crate::playwright::{
    config::{load_settings_from_visible, Settings},
    integration_routes,
};
use no_mistakes_invocation::RepoPath;
use rayon::prelude::*;
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

#[path = "edge_playwright_navigations.rs"]
mod playwright_navigations;
#[path = "edge_playwright_route_layouts.rs"]
mod playwright_route_layouts;
pub(crate) use playwright_route_layouts::collect_layout_chain_files_from_file_set;
use playwright_route_layouts::{route_and_layout_edges, with_layouts};

/// Build Playwright route-test edges for every resolved frontend app.
/// `prepared_settings` empty means no app was prepared (e.g. an unprepared
/// ad hoc caller) — fall back to loading exactly one `Settings` from disk,
/// the pre-multi-app behavior. A prepared caller instead supplies one
/// `Settings` per app (see `PreparedGraphConfig`), so a multi-`type:
/// nextjs`-app repository's route edges aren't limited to a single
/// arbitrarily-chosen app.
pub(crate) fn collect_playwright_route_edges_from_snapshot(
    root: &Path,
    config_path: Option<&Path>,
    all_files: &[PathBuf],
    facts: Option<&dyn TsFactLookup>,
    (snapshot, tsconfig, catalog): (
        &VisiblePathSnapshot,
        &crate::codebase::ts_resolver::TsConfig,
        Option<&crate::codebase::ts_resolver::TsConfigCatalog>,
    ),
    prepared_settings: PlaywrightGraphScope<'_>,
    interner: &PathInterner,
) -> PlaywrightRouteEdges {
    let loaded;
    let settings = if prepared_settings.settings.is_empty() {
        let Ok(settings) = load_settings_from_visible(root, config_path, &[], None, None, snapshot)
        else {
            return PlaywrightRouteEdges::default();
        };
        loaded = [settings];
        &loaded[..]
    } else {
        prepared_settings.settings
    };
    let mut routes = PlaywrightRouteEdges::default();
    for settings in settings {
        let app = collect_playwright_route_edges_for_settings(
            root,
            all_files,
            facts,
            (snapshot, tsconfig, catalog, prepared_settings),
            settings,
            interner,
        );
        routes.edges.extend(app.edges);
        routes.navigations.extend(app.navigations);
    }
    routes.edges.par_sort_unstable();
    routes.edges.dedup();
    routes.navigations.sort();
    routes
}

fn collect_playwright_route_edges_for_settings(
    root: &Path,
    all_files: &[PathBuf],
    facts: Option<&dyn TsFactLookup>,
    (snapshot, tsconfig, catalog, scope): (
        &VisiblePathSnapshot,
        &crate::codebase::ts_resolver::TsConfig,
        Option<&crate::codebase::ts_resolver::TsConfigCatalog>,
        PlaywrightGraphScope<'_>,
    ),
    settings: &Settings,
    interner: &PathInterner,
) -> PlaywrightRouteEdges {
    let all_file_set: HashSet<PathBuf> = all_files.iter().cloned().collect();
    let frontend_root = RepoPath::resolve_os_path(root, &settings.frontend_root);
    let routes = pipeline_routes::shared_playwright_routes(root, settings, facts, snapshot);
    if routes.is_empty() {
        return PlaywrightRouteEdges::default();
    }
    let Ok((test_files, _)) = crate::playwright::analysis::pipeline_setup::discover_graph_tests(
        root,
        settings,
        facts,
        snapshot,
        Some((tsconfig, catalog, scope.unresolved)),
    ) else {
        return PlaywrightRouteEdges::default();
    };
    let route_idx = pipeline_routes::mapped_index(root, settings, facts, &routes, snapshot);
    let selector_regexes = crate::playwright::selectors::compile_selector_regexes_with_html_ids(
        &settings.selector_attributes,
        &settings.component_selector_attributes,
        settings.html_ids,
    );
    let selector_index = Default::default();
    let test_analysis = crate::playwright::analysis::context::TestAnalysisContext {
        root,
        route_index: &route_idx,
        selector_index: &selector_index,
        navigation_helpers: &settings.navigation_helpers,
        selector_wrappers: &settings.selector_wrappers,
        selector_regexes: &selector_regexes,
        test_policy: crate::codebase::playwright_facts::occurrence::TestPolicy {
            assert_conditional_tests: false,
            allow_skipped_tests: false,
        },
    };

    let mut test_edges: Vec<PlaywrightEdge> = test_files
        .par_iter()
        .filter_map(|test_file| {
            match facts.and_then(|facts| facts.get_playwright_facts(&test_file.path)) {
                Some(playwright) => {
                    let attributes = test_file.test_id_attributes();
                    let key = PlaywrightOccurrenceKey::new(
                        &settings.navigation_helpers,
                        &settings.selector_wrappers,
                        &settings.selector_attributes,
                        &settings.component_selector_attributes,
                        settings.html_ids,
                        &attributes,
                    );
                    playwright.select(&key).map(|occurrences| {
                        test_file::analyze_test_occurrences(test_file, &test_analysis, &occurrences)
                            .edges
                    })
                }
                None => {
                    if facts.is_some_and(|facts| {
                        facts.get_playwright_parse_error(&test_file.path).is_some()
                    }) {
                        return None;
                    }
                    test_file::analyze_test_file(test_file, &test_analysis)
                        .ok()
                        .map(|analysis| analysis.edges)
                }
            }
        })
        .flatten()
        .collect();
    if let Ok(integration) = integration_routes::edges(root, settings, &routes, facts) {
        test_edges.extend(integration);
    }
    let mut navigations = Default::default();
    if let (Some(facts), Some(imports)) = (facts, scope.imports) {
        let specs = playwright_navigations::Navigations {
            facts,
            imports,
            context: &test_analysis,
            lowering: scope.navigation_lowering,
            resolve_cache: dashmap::DashMap::new(),
            lowered_files: std::sync::atomic::AtomicU64::new(0),
        };
        let pages = |pages| with_layouts(pages, &frontend_root, &all_file_set);
        let reached = specs.collect(&test_files, &routes, pages);
        test_edges.extend(reached.0);
        navigations = reached.1;
    }

    let opened: Vec<_> = test_edges
        .into_par_iter()
        .filter_map(|edge| {
            let PlaywrightEdge::Route {
                test_file,
                route_file,
                url,
                attribution,
                ..
            } = edge
            else {
                return None;
            };
            let test_file = RepoPath::resolve_os_path(root, test_file.as_str());
            let page_file = RepoPath::resolve_os_path(root, route_file.as_str());
            // Registered integration sources assert canonical pages directly.
            let config = route_idx
                .mapping_config(&url)
                .filter(|path| attribution.is_none() && all_file_set.contains(*path));
            (all_file_set.contains(&test_file) && all_file_set.contains(&page_file))
                .then_some((test_file, page_file, config))
        })
        .collect();
    let edges = route_and_layout_edges(&opened, &frontend_root, &all_file_set, interner);
    PlaywrightRouteEdges { edges, navigations }
}
