mod project_sources;

use crate::codebase::check_outcome::CheckInputFailure;
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::NoMistakesConfig;
use crate::integration_tests::types::ConfigProject;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use no_mistakes_rules_testing::vitest_project_mapping::{
    scan_projects, Options, VitestProject, RULE_ID,
};
use project_sources::vitest_projects;
use std::path::{Path, PathBuf};

pub(crate) fn check_with_files_and_catalog(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    catalog: Option<&super::PreparedVitestProjectCatalog>,
) -> Result<Vec<RuleFinding>> {
    super::selected_files::run_parallel_rule_applications(config, RULE_ID, &|rule| {
        let opts: Options = rule.try_rule_options()?;
        let target_roots = super::target_roots(root, config, rule);
        let skip = super::skip_dir_set(config);
        let files: Vec<PathBuf> = all_files
            .iter()
            .filter(|p| super::file_allowed_by_roots_and_skip(root, &skip, p, &target_roots))
            .cloned()
            .collect();
        let files = super::path_filter::filter_rule_files(root, config, rule, &files)?;
        if files.is_empty() {
            return Ok(Vec::new());
        }
        let projects: Vec<VitestProject> = vitest_projects(root, config, &opts, catalog)?
            .into_iter()
            .map(to_vitest_project)
            .collect();
        // The run already names a config that it could not read, and that config can
        // hold the project of every test.
        if projects.is_empty() && catalog.is_some_and(|catalog| !catalog.unresolved().is_empty()) {
            return Ok(Vec::new());
        }
        let findings = scan_projects(root, &opts, &files, &target_roots, &projects)?;
        if projects.is_empty() && config.tests.vitest.configs.is_none() {
            if let Some(unread) = unread_config(root, all_files, &findings) {
                return Err(unread.into());
            }
        }
        Ok(findings)
    })
}

/// Vitest reads a Vite config, and a config in a package folder, that no-mistakes
/// reads only when `tests.vitest.configs` names it. A test below one can have a project.
fn unread_config(
    root: &Path,
    all_files: &[PathBuf],
    findings: &[RuleFinding],
) -> Option<CheckInputFailure> {
    let config = all_files.iter().find(|path| {
        let name = path.file_name().and_then(|name| name.to_str());
        let named = name.is_some_and(|name| {
            name.starts_with("vite.config.") || name.starts_with("vitest.config.")
        });
        let folder = path.parent().unwrap_or(root);
        named
            && findings.iter().any(|finding| {
                crate::config::resolve(root, finding.file.as_ref()).starts_with(folder)
            })
    })?;
    let relative = relative_slash_path(root, config);
    Some(CheckInputFailure {
        file: Some(config.clone()),
        property: Some("tests.vitest.configs".to_string()),
        message: format!(
            "{relative} can hold the Vitest projects, and it is not read; list it in `tests.vitest.configs`, or declare `tests.vitest.projects`"
        ),
    })
}

fn to_vitest_project(project: ConfigProject) -> VitestProject {
    VitestProject {
        include: project.proven_include(),
        name: project.policy_name.unwrap_or_else(|| "default".to_string()),
        explicit: project.config.is_none(),
        scope: project.scope,
        unproven_include: project.unproven_include,
        exclude: project.exclude,
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
