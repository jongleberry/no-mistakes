use crate::config::v2::NoMistakesConfig;
use globset::{Glob, GlobSet, GlobSetBuilder};
use no_mistakes_rule_kernel::paths::without_dot_slash;
use std::path::Path;

use super::{
    hooks,
    project_filter::{fallback_test_path, ProjectTestFilter},
    runner::TestRunner,
    runner_filter::TestFilter as RunnerTestFilter,
};

#[derive(Clone)]
pub struct TestFileFilter {
    /// Opt-in stub/mock test globs that are always treated as test files,
    /// even when a configured suite `exclude` would otherwise drop them.
    /// `None` when unconfigured, keeping the default path a no-op.
    always_include: Option<GlobSet>,
    config_filter: Option<RunnerTestFilter>,
    pub(super) suites: Vec<TestSuiteFilter>,
}

#[derive(Clone)]
pub(super) struct TestSuiteFilter {
    pub(super) runner: TestRunner,
    pub(super) filter: ProjectTestFilter,
}

impl TestFileFilter {
    #[doc(hidden)]
    pub fn fallback_only() -> Self {
        Self {
            always_include: None,
            config_filter: None,
            suites: Vec::new(),
        }
    }

    pub fn new(root: &Path, config: &NoMistakesConfig) -> Self {
        (hooks().new_test_filter)(root, config)
    }

    #[doc(hidden)]
    pub fn from_visible(
        root: &Path,
        config: &NoMistakesConfig,
        visible_paths: &[std::path::PathBuf],
    ) -> Self {
        Self::from_visible_with_sources(root, config, visible_paths, None)
    }

    pub(crate) fn from_visible_with_sources(
        root: &Path,
        config: &NoMistakesConfig,
        visible_paths: &[std::path::PathBuf],
        sources: Option<&crate::codebase::ts_source::SourceStore>,
    ) -> Self {
        (hooks().test_filter_from_visible)(root, config, visible_paths, sources)
    }

    #[doc(hidden)]
    pub fn from_prepared_projects(
        root: &Path,
        config: &NoMistakesConfig,
        visible_paths: &[std::path::PathBuf],
        filters: Vec<(TestRunner, ProjectTestFilter)>,
    ) -> Self {
        let has_vitest = filters
            .iter()
            .any(|(runner, _)| *runner == TestRunner::Vitest);
        let legacy = (hooks().legacy_filter_from_visible)(root, config, visible_paths, has_vitest);
        Self::with_filters(legacy.ok(), filters)
    }

    pub(crate) fn with_filters(
        config_filter: Option<RunnerTestFilter>,
        filters: Vec<(TestRunner, ProjectTestFilter)>,
    ) -> Self {
        Self {
            always_include: None,
            config_filter,
            suites: filters
                .into_iter()
                .map(|(runner, filter)| TestSuiteFilter { runner, filter })
                .collect(),
        }
    }

    #[doc(hidden)]
    pub fn for_impact_from_prepared_projects(
        root: &Path,
        config: &NoMistakesConfig,
        visible_paths: &[std::path::PathBuf],
        filters: Vec<(TestRunner, ProjectTestFilter)>,
    ) -> Self {
        let mut filter = Self::from_prepared_projects(root, config, visible_paths, filters);
        filter.always_include = compile_optional_globset(&config.tests.impact.always_include_tests);
        filter
    }

    /// Filter variant for the `tests impact` query: additionally always-surfaces
    /// the stub/mock tests configured under `tests.impact.alwaysIncludeTests`,
    /// even when a suite `exclude` would drop them. This is scoped to impact and
    /// is intentionally NOT applied by `tests plan` / configured plans, which
    /// schedule tests to *run* and must respect suite excludes.
    pub fn for_impact(root: &Path, config: &NoMistakesConfig) -> Self {
        let mut filter = Self::new(root, config);
        filter.always_include = compile_optional_globset(&config.tests.impact.always_include_tests);
        filter
    }

    pub fn is_match(&self, root: &Path, path: &Path) -> bool {
        let rel = crate::codebase::ts_source::relative_slash_path(root, path);
        self.is_match_rel(&rel)
    }

    /// A test match can also be an imported helper, especially under __tests__.
    pub(crate) fn trace_test_consumers(&self, root: &Path, path: &Path) -> bool {
        crate::codebase::dependencies::extract::is_indexable(path)
            || self.is_native_member(root, path)
    }

    /// Native suite members can supply helpers to other tests. Selecting a
    /// direct match must not terminate traversal at that file.
    pub fn is_native_member(&self, root: &Path, path: &Path) -> bool {
        let rel = crate::codebase::ts_source::relative_slash_path(root, path);
        self.suites.iter().any(|suite| {
            matches!(suite.runner, TestRunner::Swift | TestRunner::Dotnet)
                && suite.filter.is_match(&rel)
        })
    }

    pub(crate) fn is_playwright_member(&self, relative: &str) -> bool {
        self.suites
            .iter()
            .any(|suite| suite.runner == TestRunner::Playwright && suite.filter.is_match(relative))
    }

    pub fn is_configured_suite_match(&self, root: &Path, path: &Path) -> bool {
        let rel = crate::codebase::ts_source::relative_slash_path(root, path);
        self.configured_suite_match(&rel) == Some(true)
    }

    pub(super) fn always_includes(&self, path: &str) -> bool {
        self.always_include
            .as_ref()
            .is_some_and(|set| set.is_match(path))
    }

    pub fn is_match_rel(&self, rel_path: &str) -> bool {
        if super::snapshot_files::is_snapshot_path(rel_path) {
            return false;
        }
        if self.always_includes(rel_path) {
            return true;
        }
        if let Some(is_match) = self.configured_suite_match(rel_path) {
            return is_match;
        }
        if self
            .config_filter
            .as_ref()
            .is_some_and(|filter| filter.is_match(rel_path))
        {
            return true;
        }
        fallback_test_path(rel_path)
    }

    fn configured_suite_match(&self, rel_path: &str) -> Option<bool> {
        let mut excluded_by_matching_suite = false;
        for suite in &self.suites {
            if !suite.filter.includes(rel_path) {
                continue;
            }
            if suite.filter.excludes(rel_path) {
                excluded_by_matching_suite |= suite.filter.rules_out(rel_path);
            } else {
                return Some(true);
            }
        }
        excluded_by_matching_suite.then_some(false)
    }
}

/// Ignore malformed globs and leave the override unset if none are valid.
fn compile_optional_globset(patterns: &[String]) -> Option<GlobSet> {
    if patterns.is_empty() {
        return None;
    }
    let mut builder = GlobSetBuilder::new();
    let mut has_valid = false;
    for pattern in patterns {
        if let Ok(glob) = Glob::new(without_dot_slash(pattern)) {
            builder.add(glob);
            has_valid = true;
        }
    }
    has_valid.then(|| builder.build().ok()).flatten()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "../test_filter/tests.rs"]
mod tests;
