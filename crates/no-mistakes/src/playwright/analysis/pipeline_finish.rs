use super::coverage::build_coverage;
use super::fetch::{
    collect_fetches_for_routes_from_snapshot, collect_fetches_for_routes_from_snapshot_with_facts,
    expand_fetch_edges,
};
use super::pipeline_setup::PlaywrightSetup;
use super::types::{Analysis, CoverageInputs, EdgeReport, TestFileAnalysis, UniqueSelectorPolicy};
use crate::playwright::config::Settings;
use anyhow::Result;
use std::path::Path;

pub(crate) fn finish_analysis(
    root: &Path,
    settings: &Settings,
    unique_selector_policy: UniqueSelectorPolicy,
    setup: PlaywrightSetup,
    test_analysis: TestFileAnalysis,
    facts: Option<&dyn crate::codebase::dependencies::graph::TsFactLookup>,
    snapshot: &crate::playwright::fsutil::VisiblePathSnapshot,
) -> Result<Analysis> {
    let route_root =
        no_mistakes_invocation::RepoPath::resolve_os_path(root, &settings.frontend_root);
    let mut edges = test_analysis.edges;
    if setup.require_routes {
        edges.extend(crate::playwright::integration_routes::edges(
            root,
            settings,
            &setup.routes,
            facts,
        )?);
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
    edges.extend(expand_fetch_edges(&edges, &fetch_idx));
    edges.sort();
    edges.dedup();
    let mut possible_edges = test_analysis.possible_edges;
    possible_edges.extend(expand_fetch_edges(&possible_edges, &fetch_idx));
    possible_edges.sort();
    possible_edges.dedup();
    possible_edges.retain(|edge| edges.binary_search(edge).is_err());
    let edge_report = EdgeReport {
        edges,
        possible_edges,
    };
    let coverage = crate::perf_trace::trace("playwright.build_coverage", || {
        build_coverage(CoverageInputs {
            root,
            routes: setup.routes.as_slice(),
            app_selectors: &setup.app_selectors,
            app_selector_occurrences: setup.app_selector_occurrences.as_slice(),
            edges: &edge_report.edges,
            possible_edges: &edge_report.possible_edges,
            helper_references: &test_analysis.helper_references,
            ignore_routes: &settings.ignore_routes,
            unique_selector_policy,
            fetch_index: &fetch_idx,
        })
    });
    // Uniqueness owns these occurrences even when htmlIds:false excludes them
    // from coverage. Retain only the records needed for low HTML diagnostics.
    let unanalyzable_html_ids = if unique_selector_policy.literal_html_ids_only {
        setup
            .app_selector_occurrences
            .iter()
            .filter(|selector| {
                selector.attribute == crate::playwright::selectors::HTML_ID_ATTRIBUTE
                    && !selector.is_literal_exact()
            })
            .map(|selector| {
                let mut record = selector.clone();
                record.file =
                    crate::playwright::fsutil::relative_string(root, &selector.file).into();
                record
            })
            .collect()
    } else {
        Vec::new()
    };
    Ok(Analysis {
        coverage,
        edges: edge_report,
        unanalyzable_html_ids,
    })
}
