//! The Jest projects of this rule, as the parser behind `tests plan jest` reads them.

use super::{build_globset, ConfigSetupData, TestFilter};
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::RunnerConfigFacts;
use no_mistakes_core::integration_tests::types::{ConfigProject, Framework, JestMatchers};
use std::path::Path;

/// `None` for a config that does not parse, such as broken JSON.
pub(super) fn projects(path: &Path, facts: &RunnerConfigFacts) -> Option<Vec<ConfigProject>> {
    facts.get(path)?.projects_for(Framework::Jest)?.ok()
}

pub(super) fn matchers(project: &ConfigProject) -> &JestMatchers {
    project
        .jest
        .as_deref()
        .expect("a Jest project has its matchers")
}

/// Whether a config has a written `testMatch` or `testRegex` pattern, even one that cannot be
/// compiled, so that a default name is no reason to check a file.
pub(super) fn name_their_tests(paths: &[&Path], facts: &RunnerConfigFacts) -> bool {
    paths.iter().any(|path| {
        projects(path, facts)
            .is_some_and(|projects| projects.iter().any(|project| matchers(project).names_tests))
    })
}

/// A project with an unread setup file gives no data here. See [`super::unjudged`].
pub(super) fn setup_data(
    root: &Path,
    path: &Path,
    visible: &no_mistakes_core::fx::PathSet,
    facts: &RunnerConfigFacts,
) -> Result<Vec<ConfigSetupData>> {
    projects(path, facts)
        .unwrap_or_default()
        .iter()
        .filter(|project| !matchers(project).setups_unread)
        .map(|project| {
            let matchers = matchers(project);
            let mut seen = no_mistakes_core::fx::FxHashSet::default();
            let setup_files = matchers.setup_files.iter();
            Ok(ConfigSetupData {
                aliases: Some(
                    no_mistakes_core::codebase::rules::runtime_aliases::Aliases::new(root, project),
                ),
                workspace: false,
                filter: filter(matchers)?,
                setup_files: setup_files
                    .filter(|path| visible.contains(*path) && seen.insert(*path))
                    .cloned()
                    .collect(),
                explicit_project: false,
                runner: super::discovery::Runner::Jest,
                project_name: None,
                unproven: false,
            })
        })
        .collect()
}

pub(super) fn filter(matchers: &JestMatchers) -> Result<TestFilter> {
    Ok(TestFilter {
        alternatives: Vec::new(),
        include: build_globset(&matchers.include)?,
        include_regex: Vec::new(),
        exclude: build_globset(&matchers.exclude)?,
        required: None,
    })
}

pub(super) fn has_setups(matchers: &JestMatchers, visible: &no_mistakes_core::fx::PathSet) -> bool {
    matchers.setups_unread
        || matchers
            .setup_files
            .iter()
            .any(|path| visible.contains(path))
}
