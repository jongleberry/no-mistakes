use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

pub const PLAYWRIGHT_COVERAGE: &str = "playwright-coverage";
pub const PLAYWRIGHT_UNIQUE_TEST_IDS: &str = "playwright-unique-test-ids";
pub const PLAYWRIGHT_UNIQUE_HTML_IDS: &str = "playwright-unique-html-ids";
pub const PLAYWRIGHT_PREFER_TEST_ID_LOCATORS: &str = "playwright-prefer-test-id-locators";
pub const PLAYWRIGHT_TEST_FLOW: &str = "playwright-test-flow";

/// The rewrite for a selector that low effort cannot read. It keeps the attribute, because
/// another attribute may not be a configured test id, and then no test finds the element.
pub fn low_effort_rewrite(attribute: &str) -> String {
    let kind = match attribute {
        crate::selectors::HTML_ID_ATTRIBUTE => "HTML",
        _ => "test",
    };
    format!(
        "use a literal {kind} id such as {attribute}=\"save-button\", or a prop with a literal default"
    )
}

/// Which Playwright coverage findings to emit. Defaults keep both gates on.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlaywrightCoverageConfig {
    #[serde(default = "default_true")]
    pub routes: bool,
    #[serde(default = "default_true")]
    pub selectors: bool,
}

impl Default for PlaywrightCoverageConfig {
    fn default() -> Self {
        Self {
            routes: true,
            selectors: true,
        }
    }
}

fn default_true() -> bool {
    true
}

/// A statically imported helper whose configured argument carries the same
/// selector value as Playwright's `getByTestId(...)`.
#[derive(Debug, Clone, Deserialize, Serialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlaywrightSelectorWrapper {
    pub module: String,
    pub export: String,
    pub test_id_argument: usize,
}

/// Opt-in supplemental route attribution. This never contributes selector coverage.
#[derive(Debug, Clone, Deserialize, Serialize, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RouteCoverageSource {
    pub framework: RouteCoverageFramework,
    /// The actual runner project name, not a Playwright project.
    pub project: String,
    /// Candidate modules, including statically imported test-registration modules.
    pub include: Vec<String>,
    /// Exact canonical route identifiers; named parameters allowed, no exemptions.
    pub routes: Vec<String>,
    pub helpers: Vec<RouteCoverageHelper>,
}

impl RouteCoverageSource {
    pub fn empty_required_field(&self) -> Option<&'static str> {
        [
            ("project", self.project.is_empty()),
            ("include", self.include.is_empty()),
            ("routes", self.routes.is_empty()),
            ("helpers", self.helpers.is_empty()),
        ]
        .into_iter()
        .find_map(|(field, empty)| empty.then_some(field))
    }

    pub fn first_noncanonical_route(&self) -> Option<(usize, &str)> {
        self.routes
            .iter()
            .map(String::as_str)
            .enumerate()
            .find(|(_, route)| {
                !route.starts_with('/')
                    || route.starts_with("//")
                    || route.contains(['*', '[', ']', '{', '}', '?', '#'])
            })
    }
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[serde(rename_all = "camelCase")]
pub enum RouteCoverageFramework {
    Vitest,
}

#[derive(Debug, Clone, Deserialize, Serialize, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RouteCoverageHelper {
    /// Exact repository-relative file or import-resolvable module specifier.
    pub module: String,
    pub export: String,
    /// Omit for an imported function; set for an imported class instance method.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    pub url_argument: usize,
}

impl RouteCoverageHelper {
    pub fn empty_field(&self) -> Option<&'static str> {
        [
            ("module", self.module.is_empty()),
            ("export", self.export.is_empty()),
            ("method", self.method.as_ref().is_some_and(String::is_empty)),
        ]
        .into_iter()
        .find_map(|(field, empty)| empty.then_some(field))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ImportRef {
    pub specifier: Arc<str>,
    pub name: Arc<str>,
}

impl ImportRef {
    pub fn new(specifier: &str, name: &str) -> Self {
        Self {
            specifier: Arc::from(specifier),
            name: Arc::from(name),
        }
    }

    pub fn is_playwright_test(&self) -> bool {
        self.specifier.as_ref() == "@playwright/test" && self.name.as_ref() == "test"
    }
}

/// `app_file` -> set of test-reachable source files that can navigate to it.
pub type RouteReachableFiles = BTreeMap<Arc<String>, BTreeSet<Arc<String>>>;

pub use crate::unresolved::{UnresolvedPlaywrightCause, UnresolvedPlaywrightProject};

/// Recorded unresolved Playwright project-selection sites.
pub type UnresolvedProjects = Mutex<BTreeSet<UnresolvedPlaywrightProject>>;
