pub use crate::facts::{DiscoveredTestFile, TestProjectContext};
use crate::playwright_config;
use crate::playwright_tests;
use crate::selectors;
use globset::GlobSet;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[cfg(test)]
mod tests;

pub struct RouteTarget {
    pub route_file: Arc<String>,
    pub pattern: Arc<String>,
    pub segments: Vec<String>,
}

pub struct AppSelectorTarget<'a> {
    pub selector: &'a selectors::AppSelector,
    pub app_file: Arc<String>,
    pub value: String,
}

pub struct TestProjectDiscovery {
    pub context: TestProjectContext,
    pub test_dir: PathBuf,
    pub include: FileMatcher,
    pub ignore: FileMatcher,
}

impl TestProjectDiscovery {
    pub fn selected(&self, root: &str, test: &str, absolute: &str) -> Option<TestProjectContext> {
        let matched = self.include.matches(root, test, absolute);
        if (!matched && !self.include.unknown) || self.ignore.matches(root, test, absolute) {
            return None;
        }
        let mut context = self.context.clone();
        context.uncertain = !matched || self.ignore.unknown;
        Some(context)
    }
}

pub struct FileMatcher {
    pub globs: GlobSet,
    pub regexes: Vec<crate::facts::test_patterns::FileRegex>,
    pub unknown: bool,
}

impl FileMatcher {
    pub fn matches(&self, relative_root: &str, relative_test: &str, absolute: &str) -> bool {
        self.globs.is_match(relative_root)
            || self.globs.is_match(relative_test)
            || self.globs.is_match(absolute)
            || self.regexes.iter().any(|regex| regex.is_match(absolute))
    }
}

pub struct TestAnalysisContext<'a> {
    pub root: &'a Path,
    pub route_index: &'a RouteIndex,
    pub selector_index: &'a SelectorIndex<'a>,
    pub navigation_helpers: &'a [String],
    pub selector_wrappers: &'a [crate::schema::PlaywrightSelectorWrapper],
    pub selector_regexes: &'a selectors::SelectorRegexes,
    pub test_policy: playwright_tests::TestPolicy,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum AppMount {
    #[default]
    Absent,
    Known(String),
    Unresolved {
        file: String,
        line: u32,
    },
}

#[derive(Default)]
pub struct RouteIndex {
    pub next_mount: AppMount,
    pub next_config: Option<PathBuf>,
    pub sveltekit_base_unreadable: bool,
    pub config_warning: Option<String>,
    pub aliases: crate::nextjs_redirect_destinations::mappings::Mappings,
    pub public_files: std::collections::BTreeSet<String>,
    pub handlers: Option<Box<RouteIndex>>,
    pub before_rewrites: std::collections::BTreeMap<String, bool>,
    pub root: Vec<RouteTarget>,
    pub literal_first: HashMap<String, Vec<RouteTarget>>,
    pub dynamic_first: Vec<RouteTarget>,
}

#[derive(Default)]
pub struct SelectorIndex<'a> {
    pub exact: HashMap<String, HashMap<String, Vec<&'a AppSelectorTarget<'a>>>>,
    pub by_attribute: HashMap<String, Vec<&'a AppSelectorTarget<'a>>>,
    pub templates_by_attribute: HashMap<String, Vec<&'a AppSelectorTarget<'a>>>,
}

/// Build a context for `project`, resolving the effective `getByTestId`
/// attribute(s) with this precedence:
///
/// 1. `override_attribute` — the explicit `tests.playwright.testIdAttribute`.
/// 2. The project's statically-read `testIdAttribute`.
/// 3. `configured_test_ids` — the declared `tests.playwright.selectors.testIds`
///    (used when the Playwright config's attribute is not statically readable,
///    e.g. it is set inside a helper function).
/// 4. The built-in `data-testid` default.
pub fn test_project_context(
    project: &playwright_config::TestProject,
    override_attribute: Option<&str>,
    configured_test_ids: &[String],
) -> TestProjectContext {
    let unreadable_browser_settings = project
        .unreadable_browser_settings
        .iter()
        .filter(|reading| !(override_attribute.is_some() && reading.key == "testIdAttribute"))
        .cloned()
        .collect();
    TestProjectContext {
        uncertain: false,
        base_url: project.base_url.clone(),
        test_id_attributes: resolve_test_id_attributes(
            project.test_id_attribute.as_deref(),
            override_attribute,
            configured_test_ids,
        ),
        unreadable_browser_settings,
    }
}

fn resolve_test_id_attributes(
    project_attribute: Option<&str>,
    override_attribute: Option<&str>,
    configured_test_ids: &[String],
) -> Vec<String> {
    if let Some(attribute) = override_attribute {
        return vec![attribute.to_string()];
    }
    if let Some(attribute) = project_attribute {
        return vec![attribute.to_string()];
    }
    if !configured_test_ids.is_empty() {
        let mut attributes = configured_test_ids.to_vec();
        attributes.sort();
        attributes.dedup();
        return attributes;
    }
    vec![playwright_config::DEFAULT_TEST_ID_ATTRIBUTE.to_string()]
}
