use super::hints_domains::{
    build_dependents, removed_http_paths_per_file, removed_queue_jobs_per_file,
    removed_route_paths_per_file, DependentDomains, RouteDependentConfig,
};
use super::TestFramework;
use no_mistakes_core::codebase::dependencies::graph::DepGraph;
use no_mistakes_core::config::v2::schema::NoMistakesConfig;
use no_mistakes_core::tests::configured_plan_candidates::CoverageHints;
use no_mistakes_core::tests::diff_parser::DiffFile;
use std::collections::HashMap;
use std::path::PathBuf;

mod selectors;
use selectors::{build_selector_dependents, removed_selectors_per_file};

/// Fully-resolved selector configuration used to drive both the diff-side
/// scan and the test-side reverse-index extraction. Keeping the pieces
/// together makes their mismatch potential explicit: the diff scan can
/// match any attribute the project tracks (incl. `componentTestIds` values
/// and the HTML `id` attribute when enabled), but the test-side extractor
/// must use the narrower `testIds` configuration for the `getByTestId`
/// mapping so app-only attributes are not back-attributed onto test-ID
/// calls. `component_test_ids` is still threaded through to the test-side
/// CSS regex compilation so `page.locator('[data-qa=...]')` can be picked
/// up when `componentTestIds` configures `data-qa`.
struct SelectorSettings {
    diff_attributes: Vec<String>,
    test_id_attributes: Vec<String>,
    component_test_ids: std::collections::BTreeMap<String, String>,
    html_ids: bool,
}

/// Build the per-run coverage hints used by `graph_candidates` to surface
/// tests at risk when a unified diff removes an identifier. Covers the
/// playwright selector, route, queue, and HTTP-call domains; returns an
/// empty `CoverageHints` for non-playwright frameworks or when no removed
/// identifier was detected across any of those domains.
pub(super) fn build_coverage_hints_from_prepared(
    prepared: &no_mistakes_core::tests::prepared_plan::PreparedTestPlanRequest,
    config: &NoMistakesConfig,
    framework: TestFramework,
    diff_files: &[DiffFile],
    all_tests: &[PathBuf],
    graph: &DepGraph,
) -> CoverageHints {
    let root = &prepared.root;
    if framework != TestFramework::Playwright {
        return CoverageHints::default();
    }
    let settings = effective_selector_settings(config);
    if settings.diff_attributes.is_empty() {
        return CoverageHints::default();
    }

    let removed_selectors = removed_selectors_per_file(diff_files, &settings.diff_attributes);
    let removed_route_paths = removed_route_paths_per_file(diff_files);
    let removed_queue_jobs = removed_queue_jobs_per_file(diff_files);
    let removed_http_paths = removed_http_paths_per_file(diff_files);

    let any_removed = !removed_selectors.is_empty()
        || !removed_route_paths.is_empty()
        || !removed_queue_jobs.is_empty()
        || !removed_http_paths.is_empty();
    if !any_removed {
        return CoverageHints::default();
    }

    // Selector parsing has its own per-test pass (it needs a different
    // SelectorRegexes config); the other three domains share a single
    // parallel pass over `all_tests`, parsing each file at most once.
    let selector_dependents = if removed_selectors.is_empty() {
        HashMap::new()
    } else {
        build_selector_dependents(all_tests, &settings)
    };
    // Pull the project's playwright navigation helpers so the dependent
    // extractor for the route domain registers `navigateTo(page, "/x")`
    // style wrappers the same way `analyze_test_occurrences` would. The
    // CLI's `--config` flag flows in via `cli_config` so an explicit
    // override path is honored — defaulting to discovery would otherwise
    // silently miss helpers configured outside the auto-detected file.
    // Falls back to an empty list if the settings cannot be loaded.
    let route_config = if removed_route_paths.is_empty() {
        RouteDependentConfig::default()
    } else {
        match no_mistakes_core::playwright::config::settings_from_loaded_v2(
            root,
            config,
            &[],
            None,
            None,
            &prepared.visible_paths,
        ) {
            Ok(settings) => {
                let base_urls = no_mistakes_core::playwright::playwright_config::load_many(
                    root,
                    &settings.playwright_configs,
                    settings.project.as_deref(),
                )
                .map(|pw| {
                    // Relative visits resolve differently against /photo and /photo/.
                    let mut urls: Vec<String> = pw
                        .projects
                        .iter()
                        .filter_map(|project| project.base_url.clone())
                        .collect();
                    urls.sort();
                    urls.dedup();
                    urls
                })
                .unwrap_or_default();
                RouteDependentConfig {
                    navigation_helpers: settings.navigation_helpers,
                    base_urls,
                }
            }
            Err(_) => RouteDependentConfig::default(),
        }
    };
    let mut domain_dependents = build_dependents(
        all_tests,
        DependentDomains {
            routes: !removed_route_paths.is_empty(),
            queues: !removed_queue_jobs.is_empty(),
            http: !removed_http_paths.is_empty(),
        },
        &route_config,
    );
    if !removed_route_paths.is_empty() {
        let navigations = graph.playwright_navigations();
        navigations.add_route_dependents(&mut domain_dependents.routes, all_tests);
    }

    CoverageHints {
        removed_selectors,
        selector_dependents,
        removed_route_paths,
        route_path_dependents: domain_dependents.routes,
        removed_queue_jobs,
        queue_job_dependents: domain_dependents.queues,
        removed_http_paths,
        http_path_dependents: domain_dependents.http,
    }
}

fn effective_selector_settings(config: &NoMistakesConfig) -> SelectorSettings {
    let selectors = &config.tests.playwright.selectors;
    let mut test_id_attributes: Vec<String> = selectors
        .test_ids
        .iter()
        .filter(|s| !s.is_empty())
        .cloned()
        .collect();
    // Match the project's own selector-attribute default (data-testid AND
    // data-pw — see playwright::config::DEFAULT_SELECTOR_ATTRIBUTES) so a
    // diff that removes `data-pw="old"` populates the hint set even when
    // the v2 config leaves `tests.playwright.selectors.testIds` unset.
    // This trades a slightly broader `getByTestId(...)` mapping for
    // consistency with how the rest of the analyzer tracks selectors.
    if test_id_attributes.is_empty() {
        test_id_attributes.extend(["data-testid", "data-pw"].iter().map(|a| a.to_string()));
    }
    test_id_attributes.sort();
    test_id_attributes.dedup();

    // The diff-side scan covers everything the project tracks: the test-id
    // attributes above, plus the HTML attributes that `componentTestIds`
    // lowers to (the values, not the JSX prop names, since the diff sees
    // the rendered attribute) and the HTML `id` attribute when enabled.
    let mut diff_attributes = test_id_attributes.clone();
    for attribute in selectors.component_test_ids.values() {
        diff_attributes.push(attribute.clone());
    }
    if selectors.html_ids {
        diff_attributes.push("id".to_string());
    }
    diff_attributes.sort();
    diff_attributes.dedup();

    SelectorSettings {
        diff_attributes,
        test_id_attributes,
        component_test_ids: selectors.component_test_ids.clone(),
        html_ids: selectors.html_ids,
    }
}
