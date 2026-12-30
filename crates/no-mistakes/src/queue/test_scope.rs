use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::testing_analysis::test_filter::TestFileFilter;
use crate::config::v2::NoMistakesConfig;
use crate::integration_tests::project_config::discovered_config_paths;
use crate::integration_tests::types::Framework;
use crate::queue::file_scope::{QueueFileScope, QueueSide};
use globset::{Glob, GlobSet, GlobSetBuilder};
use no_mistakes_rule_kernel::paths::without_dot_slash;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Default)]
pub(in crate::queue) struct ConfiguredTestScope {
    pub(super) gaps: super::lang::Gaps,
    pub(super) audit: Option<super::boundary::QueueAudit>,
    filter: Option<Arc<TestFileFilter>>,
    playwright_include: Option<GlobSet>,
    playwright_exclude: Option<GlobSet>,
    include_tests: Option<GlobSet>,
    files: QueueFileScope,
}

impl no_mistakes_queue_engine::TestScopeMatcher for ConfiguredTestScope {
    fn allow_audit(&self) -> Option<&super::boundary::QueueAudit> {
        self.audit.as_ref()
    }

    fn is_match(&self, root: &Path, path: &Path) -> bool {
        ConfiguredTestScope::is_match(self, root, path)
    }

    fn in_queue_scope(&self, side: QueueSide, file: &str) -> bool {
        self.files.contains(side, file)
    }

    fn queue_side_off(&self, side: QueueSide) -> bool {
        self.files.is_off(side)
    }
}

impl ConfiguredTestScope {
    pub(in crate::queue) fn empty() -> Self {
        Self::default()
    }

    pub(in crate::queue) fn from_session(
        root: &Path,
        config: &NoMistakesConfig,
        visible_paths: &[PathBuf],
        session: &AnalysisSession,
    ) -> Self {
        Self {
            files: QueueFileScope::from_session(root, config, session),
            ..Self::test_sources(root, config, visible_paths, session)
        }
    }

    fn test_sources(
        root: &Path,
        config: &NoMistakesConfig,
        visible_paths: &[PathBuf],
        session: &AnalysisSession,
    ) -> Self {
        if config
            .queues
            .include_tests
            .as_ref()
            .is_some_and(|include| include.is_all())
        {
            return Self::empty();
        }
        let filter = has_configured_suite_source(root, config, visible_paths)
            .then(|| session.test_file_filter_with_visible(root, config, Some(visible_paths)));
        let playwright_include = compile_globs(&config.tests.playwright.test_include);
        let playwright_exclude = compile_globs(&config.tests.playwright.test_exclude);
        let include_tests = config
            .queues
            .include_tests
            .as_ref()
            .and_then(|include| include.globset());
        Self {
            gaps: Default::default(),
            audit: None,
            filter,
            playwright_include,
            playwright_exclude,
            include_tests,
            files: QueueFileScope::default(),
        }
    }

    pub(in crate::queue) fn is_match(&self, root: &Path, path: &Path) -> bool {
        if self.include_tests.as_ref().is_some_and(|include| {
            include.is_match(crate::codebase::ts_source::relative_slash_path(root, path))
        }) {
            return false;
        }
        if self
            .filter
            .as_ref()
            .is_some_and(|filter| filter.is_configured_suite_match(root, path))
        {
            return true;
        }
        let Some(include) = &self.playwright_include else {
            return false;
        };
        let rel = crate::codebase::ts_source::relative_slash_path(root, path);
        include.is_match(&rel)
            && self
                .playwright_exclude
                .as_ref()
                .is_none_or(|exclude| !exclude.is_match(&rel))
    }
}

fn has_configured_suite_source(
    root: &Path,
    config: &NoMistakesConfig,
    visible_paths: &[PathBuf],
) -> bool {
    let tests = &config.tests;
    tests.vitest.configs.is_some()
        || !tests.vitest.projects.is_empty()
        || tests.playwright.configs.is_some()
        || !tests.playwright.projects.is_empty()
        || tests.bun.configs.is_some()
        || !tests.bun.projects.is_empty()
        || !tests.node.projects.is_empty()
        || tests.jest.configs.is_some()
        || !tests.jest.projects.is_empty()
        || !tests.dotnet.solutions.is_empty()
        || !tests.dotnet.projects.is_empty()
        || !tests.swift.packages.is_empty()
        || !tests.swift.projects.is_empty()
        || !tests.python.packages.is_empty()
        || !tests.go.modules.is_empty()
        || !tests.rust.packages.is_empty()
        || !tests.rails.apps.is_empty()
        || !tests.php.apps.is_empty()
        || !tests.java.packages.is_empty()
        || !tests.kotlin.packages.is_empty()
        || !tests.elixir.apps.is_empty()
        || !tests.dart.packages.is_empty()
        || !discovered_config_paths(root, Framework::Vitest, visible_paths).is_empty()
        || !discovered_config_paths(root, Framework::Playwright, visible_paths).is_empty()
}

fn compile_globs(patterns: &[String]) -> Option<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    let mut any = false;
    for pattern in patterns {
        if let Ok(glob) = Glob::new(without_dot_slash(pattern)) {
            builder.add(glob);
            any = true;
        }
    }
    any.then(|| builder.build().ok()).flatten()
}

pub(crate) fn job_state_baseline_paths(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    deleted: &[PathBuf],
    session: &AnalysisSession,
) -> std::collections::BTreeSet<PathBuf> {
    let Some(policy) = config
        .queues
        .job_state_as_record
        .as_ref()
        .filter(|_| crate::check_tasks::queues_configured(config))
    else {
        return Default::default();
    };
    let test_scope = ConfiguredTestScope::test_sources(root, config, files, session);
    let allow = policy.allow_globset();
    files
        .iter()
        .chain(deleted)
        .filter(|path| {
            crate::codebase::dependencies::extract::is_indexable(path)
                && !test_scope.is_match(root, path)
                && !allow
                    .as_ref()
                    .is_some_and(|allow| allow.is_match(super::relative_string(root, path)))
        })
        .cloned()
        .collect()
}
