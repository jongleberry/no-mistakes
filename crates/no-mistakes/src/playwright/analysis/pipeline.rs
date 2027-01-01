use super::pipeline_occurrences::{prepare_test_files, PrepareTestFilesOptions};
use crate::playwright::analysis::browser_setting_warnings::one_per_config_line;
use crate::playwright::analysis::context::TestAnalysisContext;
pub use crate::playwright::analysis::pipeline_entrypoints::analyze_with_policy_and_facts_from_snapshot;
#[doc(hidden)]
pub use crate::playwright::analysis::pipeline_entrypoints::analyze_with_policy_from_snapshot;
pub use crate::playwright::analysis::pipeline_facts::standalone_fact_plan;
pub(crate) use crate::playwright::analysis::pipeline_facts::{
    extend_fact_plan_with_config, standalone_facts,
};
use crate::playwright::analysis::pipeline_options::AnalysisOptions;
use crate::playwright::analysis::pipeline_routes::mapped_index;
#[doc(hidden)]
pub use crate::playwright::analysis::pipeline_selectors::{
    analyze_selectors_with_policy_and_facts_from_snapshot,
    analyze_selectors_with_policy_from_snapshot,
};
use crate::playwright::analysis::pipeline_setup::{
    collect_app_selectors, collect_playwright_routes, discover_playwright_test_files,
    PlaywrightSetup,
};
use crate::playwright::analysis::pipeline_test_analysis::{
    analyze_direct_test_files, finish_test_file_analysis, has_route_reachability_demand,
    has_text_locator_candidate,
};
use crate::playwright::analysis::pipeline_text_setup::{
    build_text_resolution_setup, TextResolutionInputs,
};
use crate::playwright::analysis::selectors_index::{app_selector_targets, selector_index};
use crate::playwright::analysis::text_edges::TextEdgeContext;
use crate::playwright::analysis::types::{Analysis, UniqueSelectorPolicy};
use crate::playwright::{config, playwright_tests, selectors};
use anyhow::Result;
use std::path::Path;
#[cfg(test)]
pub mod test_support;

pub(crate) fn analyze_with_policy_and_optional_facts(
    root: &Path,
    settings: &config::Settings,
    test_policy: playwright_tests::TestPolicy,
    mut unique_selector_policy: UniqueSelectorPolicy,
    options: AnalysisOptions<'_>,
) -> Result<Analysis> {
    let AnalysisOptions {
        require_routes,
        skip_test_file_errors,
        one_app_of_several,
        facts,
        route_import_candidate,
        graph_file_universe,
        occurrence_selection,
        snapshot,
        session,
    } = options;
    unique_selector_policy.configured_html_id_selector =
        config::has_configured_html_id_selector(settings);
    let selector_regexes = selectors::compile_selector_regexes_with_html_ids(
        &settings.selector_attributes,
        &settings.component_selector_attributes,
        settings.html_ids,
    );
    let required_routes = require_routes
        .then(|| collect_playwright_routes(root, settings, true, false, facts, snapshot))
        .transpose()?;
    let (test_files, matcher_warnings) =
        discover_playwright_test_files(root, settings, facts, snapshot, test_policy)?;
    let app_selector_setup = collect_app_selectors(
        root,
        settings,
        &unique_selector_policy,
        facts,
        snapshot,
        Some(&selector_regexes),
    )?;
    let wrapper_resolution = if settings.selector_wrappers.is_empty() {
        None
    } else {
        let paths = snapshot.paths_for(root);
        let sources = snapshot.source_store_for(root);
        let tsconfig = match route_import_candidate {
            Some((_, tsconfig)) => tsconfig.clone(),
            None => {
                let resolved =
                    crate::codebase::ts_resolver::resolve_tsconfig_from_visible_and_sources(
                        None, root, &paths, &sources,
                    );
                resolved?
            }
        };
        let workspace =
            crate::codebase::package_analysis::load_indexed_from_source_store(root, &sources)
                .unwrap_or_default();
        Some(
            crate::codebase::check_facts::PlaywrightModuleResolution::new(
                std::sync::Arc::new(tsconfig),
                std::sync::Arc::new(workspace),
                std::sync::Arc::new(paths.iter().cloned().collect()),
            ),
        )
    };
    let (prepared, demand) = crate::perf_trace::trace("playwright.test_occurrences", || {
        let sources = snapshot.source_store_for(root);
        prepare_test_files(
            &test_files,
            settings,
            &selector_regexes,
            PrepareTestFilesOptions {
                test_policy,
                skip_test_file_errors,
                facts,
                selection: occurrence_selection,
                module_resolution: wrapper_resolution.as_ref(),
                sources: Some(sources.as_ref()),
            },
        )
    })?;
    let routes = match required_routes {
        Some(routes) => routes,
        None => collect_playwright_routes(root, settings, false, demand.routes, facts, snapshot)?,
    };
    let setup = PlaywrightSetup {
        routes,
        require_routes,
        app_selectors: app_selector_setup.app_selectors,
        app_selector_occurrences: app_selector_setup.app_selector_occurrences,
    };
    let route_idx = mapped_index(root, settings, facts, &setup.routes, snapshot);
    let app_selector_targets = app_selector_targets(root, &setup.app_selectors);
    let selector_idx = selector_index(&app_selector_targets);
    let direct_context = TestAnalysisContext {
        root,
        route_index: &route_idx,
        selector_index: &selector_idx,
        navigation_helpers: &settings.navigation_helpers,
        selector_wrappers: &settings.selector_wrappers,
        selector_regexes: &selector_regexes,
        test_policy,
    };
    let mount = super::mount::candidates(&direct_context, &prepared);
    let pending = crate::perf_trace::trace("playwright.test_direct_edges", || {
        analyze_direct_test_files(prepared, &direct_context)
    });
    let text_setup = build_text_resolution_setup(
        root,
        settings,
        TextResolutionInputs {
            facts,
            graph_file_universe,
            route_import_candidate,
            routes: setup.routes.as_slice(),
            snapshot,
            has_eligible_text_locator: demand.text_locators,
            has_text_candidate: &|app_text_targets, app_text_index| {
                has_text_locator_candidate(&pending, app_text_targets, app_text_index, test_policy)
            },
            has_route_reachability_demand: &|app_text_targets, app_text_index| {
                has_route_reachability_demand(
                    root,
                    &pending,
                    app_text_targets,
                    app_text_index,
                    test_policy,
                )
            },
        },
    );
    let text_setup = text_setup?;
    let text_context = text_setup
        .has_matching_text_candidate
        .then_some(TextEdgeContext {
            app_text_targets: text_setup.app_text_targets.as_slice(),
            app_text_index: &text_setup.app_text_index,
            route_reachable_files: &text_setup.route_reachable_files,
            test_policy,
        });
    let mut test_analysis = crate::perf_trace::trace("playwright.test_text_edges", || {
        finish_test_file_analysis(pending, &direct_context, text_context.as_ref())
    });
    test_analysis.helper_references.sort();
    test_analysis.helper_references.dedup();
    let mut uses = std::mem::take(&mut test_analysis.browser_setting_uses);
    // Another app can have the selector that a call did not match here.
    uses.retain(|setting| !one_app_of_several || setting.warning.key == "baseURL");
    let lost = one_per_config_line(uses);
    let mut analysis = super::pipeline_finish::finish_analysis(
        root,
        settings,
        unique_selector_policy,
        setup,
        test_analysis,
        facts,
        (snapshot, session, &route_idx),
    )?;
    let coverage = &mut analysis.coverage;
    mount.apply(coverage);
    coverage.warnings.extend(matcher_warnings.iter().cloned());
    coverage.browser_setting_warnings = lost.iter().map(|warning| warning.message(root)).collect();
    Ok(analysis)
}
