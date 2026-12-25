mod project_sources;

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
        scan_projects(root, &opts, &files, &target_roots, &projects)
    })
}

fn to_vitest_project(project: ConfigProject) -> VitestProject {
    VitestProject {
        include: project.proven_include(),
        name: project
            .policy_name
            .unwrap_or_else(|| "default".to_string()),
        explicit: project.config.is_none(),
        scope: project.scope,
        unproven_include: project.unproven_include,
        any_folder: project.any_folder,
        exclude: project.exclude,
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
