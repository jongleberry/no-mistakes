use super::fetch::{
    collect_fetches_for_routes_from_snapshot, collect_fetches_for_routes_from_snapshot_with_facts,
};
use super::pipeline_setup::PlaywrightSetup;
use super::types::{Analysis, TestFileAnalysis, UniqueSelectorPolicy};
use crate::playwright::config::Settings;
use anyhow::Result;
use no_mistakes_playwright::analysis::pipeline_finish::finish_report;
use std::path::Path;

pub(crate) fn finish_analysis(
    root: &Path,
    settings: &Settings,
    unique_selector_policy: UniqueSelectorPolicy,
    mut setup: PlaywrightSetup,
    test_analysis: TestFileAnalysis,
    facts: Option<&dyn crate::codebase::dependencies::graph::TsFactLookup>,
    (snapshot, session, route_idx): (
        &crate::playwright::fsutil::VisiblePathSnapshot,
        Option<&crate::codebase::analysis_session::AnalysisSession>,
        &super::context::RouteIndex,
    ),
) -> Result<Analysis> {
    let route_root =
        no_mistakes_invocation::RepoPath::resolve_os_path(root, &settings.frontend_root);
    let config_warning = config_warning(root, route_idx, &test_analysis);
    let mut test_analysis = test_analysis;
    if setup.require_routes {
        test_analysis
            .edges
            .extend(crate::playwright::integration_routes::edges(
                root,
                settings,
                &setup.routes,
                facts,
            )?);
        // Only browser obligations exclude pages hidden by Next routing.
        if route_idx.aliases.has_rules() {
            std::sync::Arc::make_mut(&mut setup.routes)
                .retain(|route| !route_idx.shadows_page(&route.pattern));
        }
    }
    let fetch_idx = if setup.routes.is_empty() {
        Default::default()
    } else {
        crate::perf_trace::trace("playwright.fetches_for_routes", || {
            match facts.filter(|facts| facts.playwright_source_files().is_some()) {
                Some(facts) => collect_fetches_for_routes_from_snapshot_with_facts(
                    setup.routes.as_slice(),
                    &route_root,
                    root,
                    snapshot,
                    facts,
                    session,
                ),
                None => collect_fetches_for_routes_from_snapshot(
                    setup.routes.as_slice(),
                    &route_root,
                    root,
                    snapshot,
                ),
            }
        })?
    };
    let mut analysis = finish_report(
        root,
        &settings.ignore_routes,
        unique_selector_policy,
        setup,
        test_analysis,
        fetch_idx,
        |inputs| {
            crate::perf_trace::trace("playwright.build_coverage", || {
                super::coverage::build_coverage(inputs)
            })
        },
    );
    analysis.next_config_warnings.extend(config_warning);
    Ok(analysis)
}

pub(super) fn config_warning(
    root: &Path,
    index: &super::context::RouteIndex,
    tests: &TestFileAnalysis,
) -> Option<String> {
    if index.sveltekit_base_unreadable {
        return index.config_warning.clone();
    }
    if tests.uncertain_next_visit {
        let file =
            crate::codebase::ts_source::relative_slash_path(root, index.next_config.as_ref()?);
        return Some(format!("{file}: cannot resolve a visited Next.js redirect or rewrite. Check the path parameters and chained destinations."));
    }
    index.config_warning.clone()
}
