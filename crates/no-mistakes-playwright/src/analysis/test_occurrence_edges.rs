use super::browser_setting_warnings::{BrowserSettingUse, SettingUses};
use super::context::{DiscoveredTestFile, TestAnalysisContext};
use super::routes_index::route_specificity;
use super::types::{
    Edge, SelectorHelperReference, SelectorHelperReferenceWithValue, TestFileAnalysis,
};
use crate::facts::paths::relative_string;
use crate::facts::test_file_occurrences::TestFileOccurrences;
use crate::playwright_tests::{TestOccurrence, TestOccurrenceScope, TestStatus};
use crate::url::navigation_paths;
use std::collections::BTreeSet;
use std::path::PathBuf;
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
    let mut urls = SettingUses::new(test_file, &rel_test_file, "baseURL");
    let mut edges = route_edges(
        test_file,
        context,
        &rel_test_file,
        occurrences.urls(),
        |raw| urls.record_url(context.route_index, None, raw.line, &raw.value),
    );
    let mut calls = SettingUses::new(test_file, &rel_test_file, "testIdAttribute");
    edges.extend(selector_edges(
        context,
        &rel_test_file,
        occurrences.selectors(),
        &mut calls,
    ));
    let mut browser_setting_uses = urls.into_uses();
    browser_setting_uses.append(&mut calls.into_uses());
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
        browser_setting_uses,
    }
}

/// Link the URLs a spec opens through the code it uses. The spec itself holds no
/// call to point at, so these edges name no test and no line.
pub fn reached_route_edges(
    test_file: &DiscoveredTestFile,
    context: &TestAnalysisContext<'_>,
    urls: impl IntoIterator<Item = String>,
) -> Vec<Edge> {
    let rel_test_file = Arc::new(relative_string(context.root, &test_file.path));
    let urls: Vec<_> = urls
        .into_iter()
        .map(|value| TestOccurrence {
            value,
            status: TestStatus::Active,
            scope: TestOccurrenceScope::Test,
            test_name: None,
            describe_path: Vec::new(),
            line: 0,
        })
        .collect();
    route_edges(test_file, context, &rel_test_file, &urls, |_| ())
}

/// The absolute URLs a spec opens, itself or through the code it uses, that match
/// nothing because `baseURL` could not be read.
pub fn reached_setting_uses(
    test_file: &DiscoveredTestFile,
    context: &TestAnalysisContext<'_>,
    absolute: &BTreeSet<(String, PathBuf, u32)>,
) -> Vec<BrowserSettingUse> {
    let rel_test_file = Arc::new(relative_string(context.root, &test_file.path));
    let base_urls = test_file.base_urls();
    let mut uses = SettingUses::new(test_file, &rel_test_file, "baseURL");
    for (url, file, line) in absolute {
        if navigation_paths(url, &base_urls).is_empty() {
            let file =
                (*file != test_file.path).then(|| Arc::new(relative_string(context.root, file)));
            uses.record_url(context.route_index, file.as_ref(), *line, url);
        }
    }
    uses.into_uses()
}

fn route_edges(
    test_file: &DiscoveredTestFile,
    context: &TestAnalysisContext<'_>,
    rel_test_file: &Arc<String>,
    urls: &[TestOccurrence<String>],
    mut on_unknown_origin: impl FnMut(&TestOccurrence<String>),
) -> Vec<Edge> {
    let base_urls = test_file.base_urls();
    let mut edges = Vec::new();
    let allowed = urls.iter().filter(|raw| {
        context.test_policy.allows(raw.status) && raw.scope != TestOccurrenceScope::TeardownHook
    });
    for (raw_url, url) in allowed.flat_map(|raw| {
        let paths = context.route_index.navigation_paths(&raw.value, &base_urls);
        if paths.is_empty() {
            on_unknown_origin(raw);
        }
        paths.into_iter().map(move |path| (raw, path))
    }) {
        let matching_routes = context.route_index.matching(&url);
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
    context: &TestAnalysisContext<'_>,
    rel_test_file: &Arc<String>,
    selectors: &[TestOccurrence<crate::selectors::PlaywrightSelector>],
    uses: &mut SettingUses<'_>,
) -> Vec<Edge> {
    let mut edges = Vec::new();
    for selector in selectors {
        if !context.test_policy.allows(selector.status)
            || selector.scope == TestOccurrenceScope::TeardownHook
        {
            continue;
        }
        let matches = context.selector_index.matches(&selector.value);
        // One call has an occurrence for each attribute it can stand for.
        uses.record_selector(selector.line, &selector.value.selector, !matches.is_empty());
        let test_name = selector.test_name.clone().map(Arc::new);
        let describe_path = Arc::new(selector.describe_path.clone());
        edges.extend(matches.into_iter().map(|app_selector| Edge::Selector {
            test_file: rel_test_file.clone(),
            test_name: test_name.clone(),
            describe_path: describe_path.clone(),
            app_file: app_selector.app_file.clone(),
            attribute: app_selector.selector.attribute.clone(),
            value: app_selector.value.clone(),
            selector: selector.value.selector.clone(),
            line: selector.line,
        }));
    }
    edges
}
