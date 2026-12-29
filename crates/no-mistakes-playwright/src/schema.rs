pub use no_mistakes_rule_kernel::config::playwright::{
    PlaywrightCoverageConfig, PlaywrightSelectorWrapper, RouteCoverageFramework,
    RouteCoverageHelper, RouteCoverageSource,
};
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
