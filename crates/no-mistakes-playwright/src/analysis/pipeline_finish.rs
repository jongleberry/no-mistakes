use super::fetch_coverage::expand_fetch_edges;
use super::types::{
    Analysis, CoverageInputs, CoverageReport, EdgeReport, FetchIndex, TestFileAnalysis,
    UniqueSelectorPolicy,
};
use crate::{routes, selectors::AppSelector};
use no_mistakes_ts_facts::unread::IncompleteFile;
use std::{path::Path, sync::Arc};

pub struct PlaywrightSetup {
    pub routes: Arc<Vec<routes::Route>>,
    pub require_routes: bool,
    pub app_selectors: Vec<AppSelector>,
    pub app_selector_occurrences: Arc<Vec<AppSelector>>,
}

pub fn finish_report(
    root: &Path,
    ignore_routes: &[String],
    unique_selector_policy: UniqueSelectorPolicy,
    setup: PlaywrightSetup,
    test_analysis: TestFileAnalysis,
    (fetch_idx, incomplete_files): (FetchIndex, Vec<IncompleteFile>),
    build_coverage: impl FnOnce(CoverageInputs<'_>) -> CoverageReport,
) -> Analysis {
    let mut edges = test_analysis.edges;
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
    let coverage = build_coverage(CoverageInputs {
        root,
        routes: setup.routes.as_slice(),
        app_selectors: &setup.app_selectors,
        app_selector_occurrences: setup.app_selector_occurrences.as_slice(),
        edges: &edge_report.edges,
        possible_edges: &edge_report.possible_edges,
        helper_references: &test_analysis.helper_references,
        ignore_routes,
        unique_selector_policy,
        fetch_index: &fetch_idx,
    });
    // Uniqueness owns these occurrences even when htmlIds:false excludes them
    // from coverage. Retain only the records needed for low HTML diagnostics.
    let unanalyzable_html_ids = if unique_selector_policy.literal_html_ids_only {
        setup
            .app_selector_occurrences
            .iter()
            .filter(|selector| {
                selector.attribute == crate::selectors::HTML_ID_ATTRIBUTE
                    && !selector.is_literal_exact()
            })
            .map(|selector| {
                let mut record = selector.clone();
                record.file = crate::facts::paths::relative_string(root, &selector.file).into();
                record
            })
            .collect()
    } else {
        Vec::new()
    };
    Analysis {
        coverage,
        edges: edge_report,
        incomplete_files,
        next_config_warnings: Vec::new(),
        unanalyzable_html_ids,
    }
}
