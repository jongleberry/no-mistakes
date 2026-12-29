use crate::config::v2::schema::NoMistakesConfig;
use crate::integration_tests::types::ConfigProject;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::filters::runner_project_filter;
use super::projects;
use super::types::TestRunner;

pub(super) fn runner_reserved_tests_from_visible(
    root: &Path,
    config: &NoMistakesConfig,
    runner: TestRunner,
    files: &[PathBuf],
    prepared_projects: Option<Vec<ConfigProject>>,
    visible_paths: &[PathBuf],
    tsconfig: &crate::codebase::ts_resolver::TsConfig,
) -> BTreeSet<PathBuf> {
    let reserved_runner = match runner {
        TestRunner::Vitest => TestRunner::Playwright,
        TestRunner::Playwright => TestRunner::Vitest,
        TestRunner::Dotnet
        | TestRunner::Swift
        | TestRunner::Python
        | TestRunner::Go
        | TestRunner::Cargo
        | TestRunner::Rails
        | TestRunner::Php
        | TestRunner::Java
        | TestRunner::Kotlin
        | TestRunner::Elixir
        | TestRunner::Dart
        | TestRunner::Jest
        | TestRunner::Bun
        | TestRunner::Node => return BTreeSet::new(),
    };
    let reserved_projects = prepared_projects.unwrap_or_else(|| {
        projects::runner_projects_lossy_from_visible(
            root,
            config,
            reserved_runner,
            visible_paths,
            tsconfig,
        )
    });
    certain_tests(root, files, reserved_runner, reserved_projects)
}

/// The tests that these projects certainly own. A test that an unread config only
/// possibly owns is left out, so it stays in the plan of the other runner too.
pub(super) fn certain_tests(
    root: &Path,
    files: &[PathBuf],
    runner: TestRunner,
    projects: Vec<ConfigProject>,
) -> BTreeSet<PathBuf> {
    let filters = projects
        .into_iter()
        .filter_map(|mut project| {
            project.include = project.proven_include();
            runner_project_filter(runner, &project).ok()
        })
        .collect::<Vec<_>>();
    if filters.is_empty() {
        return BTreeSet::new();
    }
    files
        .iter()
        .filter(|path| {
            let rel = crate::codebase::ts_source::relative_slash_path(root, path);
            filters.iter().any(|filter| filter.is_match(&rel))
        })
        .cloned()
        .collect()
}
