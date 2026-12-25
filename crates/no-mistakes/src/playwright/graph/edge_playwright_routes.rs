use crate::codebase::analysis_session::PathInterner;
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::playwright_facts::occurrence::TestPolicy;
use crate::codebase::playwright_hooks::{PlaywrightGraphScope, PlaywrightRouteEdges};
use crate::codebase::ts_resolver::{TsConfig, TsConfigCatalog};
use crate::codebase::ts_source::VisiblePathSnapshot;
use crate::playwright::analysis::{
    context::TestAnalysisContext, pipeline_routes::shared_playwright_routes,
    pipeline_setup::discover_graph_tests, routes_index::route_index, types::Edge as PlaywrightEdge,
};
use crate::playwright::selectors::compile_selector_regexes_with_html_ids;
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

#[path = "edge_playwright_navigation_cache.rs"]
mod playwright_navigation_cache;
#[path = "edge_playwright_navigations.rs"]
mod playwright_navigations;
#[path = "edge_playwright_route_layouts.rs"]
mod playwright_route_layouts;
pub(crate) use playwright_route_layouts::collect_layout_chain_files_from_file_set;
use playwright_route_layouts::{route_and_layout_edges, with_layouts};

/// Build Playwright route-test edges for every resolved frontend app.
pub(crate) fn collect_playwright_route_edges_from_snapshot(
    root: &Path,
    config_path: Option<&Path>,
    all_files: &[PathBuf],
    facts: Option<&dyn TsFactLookup>,
    (snapshot, tsconfig, catalog): (&VisiblePathSnapshot, &TsConfig, Option<&TsConfigCatalog>),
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
    let cache = playwright_navigation_cache::NavigationCache::default();
    let mut routes = PlaywrightRouteEdges::default();
    for settings in settings {
        let app = collect_playwright_route_edges_for_settings(
            root,
            all_files,
            facts,
            (snapshot, tsconfig, catalog, prepared_settings, &cache),
            settings,
            interner,
        );
        routes.edges.extend(app.edges);
        routes.navigations.extend(app.navigations);
    }
    let lowered = cache.lowered_count();
    if lowered > 0 {
        no_mistakes_ts_facts::hooks::record_work("playwright.navigation_files", lowered);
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
    (snapshot, tsconfig, catalog, scope, cache): (
        &VisiblePathSnapshot,
        &TsConfig,
        Option<&TsConfigCatalog>,
        PlaywrightGraphScope<'_>,
        &playwright_navigation_cache::NavigationCache,
    ),
    settings: &Settings,
    interner: &PathInterner,
) -> PlaywrightRouteEdges {
    let routes = shared_playwright_routes(root, settings, facts, snapshot);
    if routes.is_empty() {
        return PlaywrightRouteEdges::default();
    }
    let all_file_set: HashSet<PathBuf> = all_files.iter().cloned().collect();
    let frontend_root = RepoPath::resolve_os_path(root, &settings.frontend_root);
    let mut test_edges: Vec<PlaywrightEdge> = Vec::new();
    let mut navigations = Default::default();
    if let Ok(integration) = integration_routes::edges(root, settings, &routes, facts) {
        test_edges.extend(integration);
    }
    if !scope.integration_routes_only {
        if let Ok((test_files, _)) = discover_graph_tests(
            root,
            settings,
            facts,
            snapshot,
            Some((tsconfig, catalog, scope.unresolved)),
        ) {
            let route_idx = route_index(root, &routes);
            let selector_regexes = compile_selector_regexes_with_html_ids(
                &settings.selector_attributes,
                &settings.component_selector_attributes,
                settings.html_ids,
            );
            let selector_index = Default::default();
            let test_analysis = TestAnalysisContext {
                root,
                route_index: &route_idx,
                selector_index: &selector_index,
                navigation_helpers: &settings.navigation_helpers,
                selector_wrappers: &settings.selector_wrappers,
                selector_regexes: &selector_regexes,
                test_policy: TestPolicy {
                    assert_conditional_tests: false,
                    allow_skipped_tests: false,
                },
            };
            test_edges.extend(playwright_navigations::direct_test_edges(
                &test_files,
                facts,
                settings,
                &test_analysis,
            ));
            if let (Some(facts), Some(imports)) = (facts, scope.imports) {
                let owned_sources = scope
                    .sources
                    .is_none()
                    .then(|| snapshot.source_store_for(root));
                let specs = playwright_navigations::Navigations {
                    facts,
                    imports,
                    sources: scope.sources.or(owned_sources.as_deref()),
                    cache,
                    context: &test_analysis,
                };
                let pages = |pages| with_layouts(pages, &frontend_root, &all_file_set);
                let reached = specs.collect(&test_files, &routes, pages);
                test_edges.extend(reached.0);
                navigations = reached.1;
            }
        }
    }
    let opened: Vec<_> = test_edges
        .into_par_iter()
        .filter_map(|edge| {
            let PlaywrightEdge::Route {
                test_file,
                route_file,
                ..
            } = edge
            else {
                return None;
            };
            let test_file = RepoPath::resolve_os_path(root, test_file.as_str());
            let page_file = RepoPath::resolve_os_path(root, route_file.as_str());
            (all_file_set.contains(&test_file) && all_file_set.contains(&page_file))
                .then_some((test_file, page_file))
        })
        .collect();
    let edges = route_and_layout_edges(&opened, &frontend_root, &all_file_set, interner);
    PlaywrightRouteEdges { edges, navigations }
}
