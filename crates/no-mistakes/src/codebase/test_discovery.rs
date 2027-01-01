mod any_folder;
mod cargo_targets;
mod class_support;
mod dotnet_ownership;
mod dotnet_projects;
mod filters;
mod go_commands;
mod kotlin;
pub use kotlin::KotlinTasks;
mod lang_projects;
mod lang_targets;
mod linked_discovery;
mod named_projects;
mod ownership;
pub(crate) use super::testing_analysis::project_patterns;
mod projects;
pub use projects::runner_projects_from_visible_with_catalog;
mod python_commands;
pub(crate) mod python_layout;
mod python_support;
pub use python_commands::configure_python_tests;
mod reserved;
mod runtime_include;
mod swift_projects;
mod targets;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
pub(crate) mod traversal;
mod types;
use crate::config::v2::schema::NoMistakesConfig;
use anyhow::Result;
use std::path::{Path, PathBuf};

pub use super::testing_analysis::plan::FrameworkPreparationPlan;
pub use cargo_targets::cargo_base_command;
#[doc(hidden)]
pub use dotnet_ownership::could_own_with_facts;
pub use dotnet_ownership::dotnet_failure_could_own;
pub use filters::fallback_runner_match;
#[doc(hidden)]
pub use filters::{compile_any_folder_filter, compile_project_filter};
pub use filters::{fallback_test_path, ProjectTestFilter};
pub use named_projects::RunnerProjects;
pub(crate) use named_projects::{NamedProjects, Ownership};
pub use no_mistakes_rule_kernel::paths::literal_path_glob;
use ownership::owning_projects;
pub use project_patterns::project_dependency_patterns;
#[doc(hidden)]
pub use python_layout::is_python_test_name;
pub use python_support::split_python_support;
pub use targets::TestExecutionTarget;
pub use types::{DiscoveredTests, PreparedRunnerProject, TestRunner};
/// Like `compile_project_filter`, with the tests that an unread config can also own.
/// Only the tests it certainly owns are confirmed. For plans, which may be too broad.
pub fn runner_candidate_filter(
    runner: TestRunner,
    project: &ConfigProject,
) -> anyhow::Result<ProjectTestFilter> {
    with_default_suite(project, runner_primary_filter(runner, project)?)
}

pub(crate) fn runner_primary_filter(
    runner: TestRunner,
    project: &ConfigProject,
) -> anyhow::Result<ProjectTestFilter> {
    if runner == TestRunner::Vitest {
        let possible = &project.unproven_include;
        return ProjectTestFilter::vitest(&project.proven_include(), &project.exclude, possible);
    }
    filters::compile_primary_filter(project)
}

fn with_default_suite(
    project: &ConfigProject,
    filter: ProjectTestFilter,
) -> anyhow::Result<ProjectTestFilter> {
    let Some(suite) = project
        .additional_suites
        .iter()
        .find(|suite| suite.runs_by_default)
    else {
        return Ok(filter);
    };
    let types = ProjectTestFilter::vitest(&suite.include, &suite.exclude, &[])?;
    filter.with_typecheck(
        types,
        suite.runtime_include.as_deref(),
        !project.any_folder.include.is_empty(),
    )
}

pub fn playwright_fallback_target(
    config: Option<&str>,
    project: Option<&str>,
    test: &str,
) -> TestExecutionTarget {
    targets::target_for(TestRunner::Playwright, config, false, project, test)
}

include!("test_discovery/prepared.rs");
include!("test_discovery/prepared_catalog.rs");
include!("test_discovery/prepared_vitest_resolution.rs");
include!("test_discovery/prepared_vitest_reparse.rs");
include!("test_discovery/prepared_vitest_setup.rs");
use crate::integration_tests::types::ConfigProject;
use std::collections::{BTreeMap, BTreeSet};
#[derive(Clone, Copy)]
struct DiscoveryRequest<'a> {
    root: &'a Path,
    config: &'a NoMistakesConfig,
    runner: TestRunner,
    visible_paths: &'a [PathBuf],
    tsconfig: &'a crate::codebase::ts_resolver::TsConfig,
    swift_facts: Option<&'a crate::codebase::swift::SwiftFactMap>,
    sources: Option<&'a crate::codebase::ts_source::SourceStore>,
    linked_tests: Option<&'a linked_discovery::LinkedTestMap>,
    retain_lang_facts: bool,
    go_module_boundaries: Option<&'a crate::codebase::lang_frontends::GoModuleBoundaries>,
}
include!("test_discovery/dart_suites.rs");
// A second config can enable type checking independently of the inferred
// default. A single dynamic config already has a project fallback warning.
fn secondary_config_dirs(request: DiscoveryRequest<'_>) -> BTreeSet<&Path> {
    use crate::integration_tests::test_config::vitest::is_vitest_project_config;
    let vitest = &request.config.tests.vitest;
    let dirs = &vitest.working_directories;
    if request.runner != TestRunner::Vitest || vitest.configs.is_some() || dirs.is_empty() {
        return BTreeSet::new();
    }
    let inferred: BTreeSet<_> = dirs.values().map(|dir| request.root.join(dir)).collect();
    request
        .visible_paths
        .iter()
        .filter_map(|path| {
            let dir = path.parent()?;
            if !inferred.contains(dir) || !is_vitest_project_config(path) {
                return None;
            }
            let rel = crate::codebase::ts_source::relative_slash_path(request.root, path);
            (!dirs.contains_key(&rel)).then_some(dir)
        })
        .collect()
}

include!("test_discovery/discover.rs");
include!("test_discovery/api.rs");

pub(crate) fn resolve_tsconfig_lossy(
    root: &Path,
    visible_paths: &[PathBuf],
) -> crate::codebase::ts_resolver::TsConfig {
    crate::codebase::ts_resolver::resolve_tsconfig_from_visible(None, root, visible_paths)
        .unwrap_or_else(|_| crate::codebase::ts_resolver::TsConfig {
            dir: root.to_path_buf(),
            paths: Vec::new(),
            paths_dir: root.to_path_buf(),
            base_url: None,
        })
}
/// Absent tests cannot occur in the list of discovered test files. Use the
/// prepared runner patterns, falling back to names only for unconfigured runners.
#[doc(hidden)]
pub fn omitted_test_matches(
    filters: &[(TestRunner, ProjectTestFilter)],
    runner: Option<TestRunner>,
    rel: &str,
) -> bool {
    let mut applicable = filters
        .iter()
        .filter(|(kind, _)| runner.is_none_or(|requested| requested == *kind))
        .peekable();
    if applicable.peek().is_none() {
        return runner.map_or_else(
            || fallback_test_path(rel),
            |kind| fallback_runner_match(kind, rel),
        );
    }
    applicable.any(|(_, filter)| filter.is_match(rel))
}

pub(crate) fn omitted_runner_configs(
    root: &Path,
    config: &NoMistakesConfig,
    runners: &[TestRunner],
    missing: &[PathBuf],
) -> crate::fx::PathSet {
    use crate::integration_tests::project_config::{
        config_values_from_visible, resolve_config_path,
    };
    runners
        .iter()
        .copied()
        .filter(|runner| runner.has_js_runner_config())
        .flat_map(|runner| {
            let (configured, _) = projects::runner_config(config, runner);
            config_values_from_visible(root, runner, configured, missing)
        })
        .map(|name| resolve_config_path(root, &name))
        .collect()
}
