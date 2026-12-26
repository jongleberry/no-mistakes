pub use crate::facts::text::SelectorRef;
use no_mistakes_ts_facts::unread::IncompleteFile;
use serde::Serialize;
use std::path::Path;
use std::sync::Arc;

pub use super::helper_references::{
    SelectorHelperReference, SelectorHelperReferenceWithValue, TestFileAnalysis,
};
use crate::routes::Route;
use crate::selectors;

#[path = "types/summary.rs"]
mod summary;
pub use summary::Summary;
#[path = "types/incomplete.rs"]
mod incomplete;
pub use incomplete::WithIncompleteFiles;
#[path = "types/test_ref.rs"]
mod test_ref;
pub use test_ref::{RouteCoverageAttribution, TestRef};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverageRoute {
    #[serde(skip)]
    pub(crate) unresolved_mount: Option<(String, u32)>,
    pub route: String,
    pub file: String,
    pub covered: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub possible_tests: Vec<String>,
    pub tests: Vec<String>,
    pub tests_detail: Vec<TestRef>,
    pub urls: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverageSelector {
    pub attribute: String,
    pub value: String,
    pub file: String,
    pub covered: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub possible_tests: Vec<String>,
    pub unsupported_dynamic: bool,
    pub tests: Vec<String>,
    pub tests_detail: Vec<TestRef>,
    pub selectors: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub helper_references: Vec<SelectorHelperReference>,
    #[serde(skip)]
    pub line: usize,
    #[serde(skip)]
    pub literal_exact: bool,
    /// The element may never get this value.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub uncertain: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverageFetch {
    pub method: String,
    pub path: String,
    pub covered: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub possible_tests: Vec<String>,
    pub tests: Vec<String>,
    pub tests_detail: Vec<TestRef>,
    pub route_files: Vec<String>,
}

pub use no_mistakes_ts_analysis::playwright_selectors::{DuplicateSelector, UniqueSelectorPolicy};

mod coverage_report;
use coverage_report::is_arc_empty;
pub use coverage_report::CoverageReport;

#[derive(Eq, PartialEq, Ord, PartialOrd, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Edge {
    #[serde(rename_all = "camelCase")]
    Fetch {
        test_file: Arc<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        test_name: Option<Arc<String>>,
        #[serde(skip_serializing_if = "is_arc_empty", default)]
        describe_path: Arc<Vec<String>>,
        route_file: Arc<String>,
        route: Arc<String>,
        method: String,
        path: String,
        side: String,
        cached: bool,
    },
    #[serde(rename_all = "camelCase")]
    Route {
        test_file: Arc<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        test_name: Option<Arc<String>>,
        #[serde(skip_serializing_if = "is_arc_empty", default)]
        describe_path: Arc<Vec<String>>,
        route_file: Arc<String>,
        route: Arc<String>,
        url: Arc<String>,
        hook: bool,
        line: u32,
        #[serde(skip_serializing_if = "Option::is_none")]
        attribution: Option<RouteCoverageAttribution>,
    },
    #[serde(rename_all = "camelCase")]
    Selector {
        test_file: Arc<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        test_name: Option<Arc<String>>,
        #[serde(skip_serializing_if = "is_arc_empty", default)]
        describe_path: Arc<Vec<String>>,
        app_file: Arc<String>,
        attribute: String,
        value: String,
        selector: String,
        line: u32,
    },
    #[serde(rename_all = "camelCase")]
    LocatorText {
        test_file: Arc<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        test_name: Option<Arc<String>>,
        #[serde(skip_serializing_if = "is_arc_empty", default)]
        describe_path: Arc<Vec<String>>,
        app_file: Arc<String>,
        locator_kind: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        role: Option<String>,
        text: String,
        locator: String,
        #[serde(skip_serializing)]
        test_id_attributes: Vec<String>,
        selector_refs: Vec<SelectorRef>,
        reasons: Vec<String>,
        line: u32,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EdgeReport {
    pub edges: Vec<Edge>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub possible_edges: Vec<Edge>,
}

impl EdgeReport {
    pub fn candidates(&self) -> impl Iterator<Item = &Edge> {
        self.edges.iter().chain(&self.possible_edges)
    }
}

#[derive(Serialize)]
pub struct RelatedReport {
    pub tests: Vec<String>,
    pub fetch_apis: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    pub coverage: CoverageReport,
    pub edges: EdgeReport,
    /// Files a route reaches that could not be read or parsed, so their fetch
    /// calls are missing. [`WithIncompleteFiles`] adds them to each report.
    #[serde(skip)]
    pub incomplete_files: Vec<IncompleteFile>,
    /// Diagnostic-only records have root-relative paths and never enter coverage output.
    #[serde(skip)]
    pub unanalyzable_html_ids: Vec<selectors::AppSelector>,
}

pub struct CoverageInputs<'a> {
    pub root: &'a Path,
    pub routes: &'a [Route],
    pub app_selectors: &'a [selectors::AppSelector],
    pub app_selector_occurrences: &'a [selectors::AppSelector],
    pub edges: &'a [Edge],
    pub possible_edges: &'a [Edge],
    pub helper_references: &'a [SelectorHelperReferenceWithValue],
    pub ignore_routes: &'a [String],
    pub unique_selector_policy: UniqueSelectorPolicy,
    pub fetch_index: &'a FetchIndex,
}

pub type FetchIndex =
    std::collections::HashMap<String, Vec<no_mistakes_ts_analysis::fetch::types::FetchOccurrence>>;
pub type SelectorCoverageKey = (Arc<String>, String, String);
pub type CoverageLinks = (
    std::collections::BTreeSet<Arc<String>>,
    std::collections::BTreeSet<String>,
);
