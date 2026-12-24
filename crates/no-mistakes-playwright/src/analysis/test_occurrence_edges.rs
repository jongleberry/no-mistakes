use super::context::{DiscoveredTestFile, TestAnalysisContext};
use super::routes_index::route_specificity;
use super::types::{
    Edge, SelectorHelperReference, SelectorHelperReferenceWithValue, TestFileAnalysis,
};
use crate::facts::paths::relative_string;
use crate::facts::test_file_occurrences::TestFileOccurrences;
use crate::matcher;
use crate::playwright_tests::{TestOccurrence, TestOccurrenceScope};
use crate::url::normalize_url;
use std::sync::Arc;

pub fn analyze_prepared_test_occurrences(
    test_file: &DiscoveredTestFile,
    context: &TestAnalysisContext<'_>,
    occurrences: &TestFileOccurrences,
) -> TestFileAnalysis {
    // Legacy route-graph callers only consume direct edges. The full pipeline
    // appends text edges later with its one shared app-text index.
    analyze_direct_test_occurrences(test_file, context, occurrences)
}

pub fn analyze_direct_test_occurrences(
    test_file: &DiscoveredTestFile,
    context: &TestAnalysisContext<'_>,
    occurrences: &TestFileOccurrences,
) -> TestFileAnalysis {
    let rel_test_file = Arc::new(relative_string(context.root, &test_file.path));
    let mut warnings = Vec::new();
    let mut edges = route_edges(
        test_file,
        context,
        &rel_test_file,
        occurrences.urls(),
        &mut warnings,
    );
    edges.extend(selector_edges(
        test_file,
        context,
        &rel_test_file,
        occurrences.selectors(),
        &mut warnings,
    ));
    let test_id_attributes = test_file.test_id_attributes();
    let helper_references = occurrences
        .helper_references()
        .iter()
        .filter(|reference| context.test_policy.allows(reference.status))
        .filter(|reference| reference.scope != TestOccurrenceScope::TeardownHook)
        .flat_map(|reference| {
            let value = reference.value.value.clone();
            let helper_reference = SelectorHelperReference {
                test_file: rel_test_file.clone(),
                line: reference.line,
                call: reference.value.call.clone(),
            };
            test_id_attributes.iter().cloned().map(move |attribute| {
                SelectorHelperReferenceWithValue {
                    attribute,
                    value: value.clone(),
                    reference: helper_reference.clone(),
                }
            })
        })
        .collect();
    TestFileAnalysis {
        edges,
        possible_edges: Vec::new(),
        helper_references,
        browser_setting_warnings: warnings,
    }
}

fn route_edges(
    test_file: &DiscoveredTestFile,
    context: &TestAnalysisContext<'_>,
    rel_test_file: &Arc<String>,
    urls: &[TestOccurrence<String>],
    warnings: &mut Vec<super::helper_references::BrowserSettingWarning>,
) -> Vec<Edge> {
    let base_urls = test_file.base_urls();
    let unreadable_base = test_file.unreadable_browser_settings("baseURL");
    let mut warned = std::collections::BTreeSet::new();
    let mut edges = Vec::new();
    for raw_url in urls {
        if !context.test_policy.allows(raw_url.status)
            || raw_url.scope == TestOccurrenceScope::TeardownHook
        {
            continue;
        }
        let Some(url) = normalize_url(&raw_url.value, &base_urls) else {
            // An absolute URL matched nothing. When the project's `baseURL`
            // could not be read it may hold the matching prefix, so the miss
            // is not certainly benign and the unreadable setting matters.
            if (raw_url.value.starts_with("http://") || raw_url.value.starts_with("https://"))
                && !unreadable_base.is_empty()
            {
                super::helper_references::push_browser_setting_warnings(
                    warnings,
                    &mut warned,
                    &unreadable_base,
                    "baseURL",
                    rel_test_file,
                    raw_url.line,
                    &raw_url.value,
                );
            }
            continue;
        };
        let ref_segments = matcher::reference_segments(&url);
        let matching_routes: Vec<_> = context
            .route_index
            .candidates(&ref_segments)
            .into_iter()
            .filter(|route| matcher::matches_segments(&ref_segments, &route.segments))
            .collect();
        let Some(best_specificity) = matching_routes
            .iter()
            .map(|route| route_specificity(&route.segments))
            .max()
        else {
            continue;
        };
        let test_name = raw_url.test_name.clone().map(Arc::new);
        let describe_path = Arc::new(raw_url.describe_path.clone());
        let url = Arc::new(url);
        edges.extend(
            matching_routes
                .into_iter()
                .filter(|route| route_specificity(&route.segments) == best_specificity)
                .map(|route| Edge::Route {
                    attribution: None,
                    test_file: rel_test_file.clone(),
                    test_name: test_name.clone(),
                    describe_path: describe_path.clone(),
                    route_file: route.route_file.clone(),
                    route: route.pattern.clone(),
                    url: url.clone(),
                    hook: raw_url.scope == TestOccurrenceScope::Hook,
                    line: raw_url.line,
                }),
        );
    }
    edges
}

fn selector_edges(
    test_file: &DiscoveredTestFile,
    context: &TestAnalysisContext<'_>,
    rel_test_file: &Arc<String>,
    selectors: &[TestOccurrence<crate::selectors::PlaywrightSelector>],
    warnings: &mut Vec<super::helper_references::BrowserSettingWarning>,
) -> Vec<Edge> {
    let unreadable_attribute = test_file.unreadable_browser_settings("testIdAttribute");
    let mut warned = std::collections::BTreeSet::new();
    let mut edges = Vec::new();
    for selector in selectors {
        if !context.test_policy.allows(selector.status)
            || selector.scope == TestOccurrenceScope::TeardownHook
        {
            continue;
        }
        // `getByTestId` extraction writes the call text as the selector. With
        // no readable attribute the extraction fell back, so the use matters.
        if selector.value.selector.starts_with("getByTestId(") && !unreadable_attribute.is_empty() {
            super::helper_references::push_browser_setting_warnings(
                warnings,
                &mut warned,
                &unreadable_attribute,
                "testIdAttribute",
                rel_test_file,
                selector.line,
                &selector.value.selector,
            );
        }
        let test_name = selector.test_name.clone().map(Arc::new);
        let describe_path = Arc::new(selector.describe_path.clone());
        edges.extend(
            context
                .selector_index
                .matches(&selector.value)
                .into_iter()
                .map(|app_selector| Edge::Selector {
                    test_file: rel_test_file.clone(),
                    test_name: test_name.clone(),
                    describe_path: describe_path.clone(),
                    app_file: app_selector.app_file.clone(),
                    attribute: app_selector.selector.attribute.clone(),
                    value: app_selector.value.clone(),
                    selector: selector.value.selector.clone(),
                    line: selector.line,
                }),
        );
    }
    edges
}
