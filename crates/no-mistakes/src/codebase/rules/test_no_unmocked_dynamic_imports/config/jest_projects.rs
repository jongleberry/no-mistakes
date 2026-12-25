//! The Jest projects of this rule, as the parser behind `tests plan jest` reads them.

use super::{build_globset, ConfigSetupData, TestFilter};
use crate::codebase::check_facts::RunnerConfigFacts;
use crate::integration_tests::types::{ConfigProject, Framework, JestMatchers, VitestSetupField};
use anyhow::Result;
use std::path::{Path, PathBuf};

/// `None` for a config that does not parse, such as broken JSON.
pub(super) fn projects(path: &Path, facts: &RunnerConfigFacts) -> Option<Vec<ConfigProject>> {
    facts.get(path)?.projects_for(Framework::Jest)?.ok()
}

pub(super) fn matchers(project: &ConfigProject) -> &JestMatchers {
    project.jest.as_deref().expect("a Jest project has its matchers")
}

/// Whether the configs settle which tests Jest runs, so that a default name is no reason
/// to check a file.
pub(super) fn name_their_tests(paths: &[&Path], facts: &RunnerConfigFacts) -> bool {
    paths.iter().any(|path| {
        projects(path, facts)
            .is_some_and(|projects| projects.iter().any(|project| matchers(project).names_tests))
    })
}

pub(super) fn setup_data(
    path: &Path,
    visible: &crate::fx::PathSet,
    facts: &RunnerConfigFacts,
) -> Result<Vec<ConfigSetupData>> {
    projects(path, facts)
        .unwrap_or_default()
        .into_iter()
        .map(|project| {
            let matchers = matchers(&project);
            Ok(ConfigSetupData {
                workspace: false,
                filter: TestFilter {
                    alternatives: Vec::new(),
                    include: build_globset(&matchers.include)?,
                    include_regex: Vec::new(),
                    exclude: build_globset(&matchers.exclude)?,
                    required: None,
                },
                setup_files: setup_files(&project, visible),
                explicit_project: false,
                runner: super::discovery::Runner::Jest,
                project_name: None,
                unproven: false,
            })
        })
        .collect()
}

/// The setup files that run in each test file, so not `globalSetup`.
pub(super) fn setup_files(project: &ConfigProject, visible: &crate::fx::PathSet) -> Vec<PathBuf> {
    let mut seen = std::collections::HashSet::new();
    project
        .vitest_setup
        .iter()
        .filter(|setup| {
            matches!(
                setup.field,
                VitestSetupField::SetupFiles | VitestSetupField::SetupFilesAfterEnv
            )
        })
        .filter_map(|setup| setup.resolved_path.clone())
        .filter(|path| visible.contains(path) && seen.insert(path.clone()))
        .collect()
}

/// Whether tests of the project have setup files. When its folder is not known, a file
/// that is written relative to it cannot be looked up, so it counts.
pub(super) fn has_setups(project: &ConfigProject, visible: &crate::fx::PathSet) -> bool {
    if matchers(project).folder.is_some() {
        return !setup_files(project, visible).is_empty();
    }
    project.vitest_setup.iter().any(|setup| {
        matches!(
            setup.field,
            VitestSetupField::SetupFiles | VitestSetupField::SetupFilesAfterEnv
        ) && setup
            .specifier
            .as_ref()
            .is_none_or(|specifier| specifier.starts_with(['.', '/']))
    })
}
