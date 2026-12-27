mod project_sources;

use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::test_discovery::{NamedProjects, TestRunner};
use crate::codebase::ts_source::{relative_slash_path, VisiblePathSnapshot};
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
    snapshot: &VisiblePathSnapshot,
    facts: Option<&CheckFactMap>,
) -> Result<Vec<RuleFinding>> {
    let standalone;
    let playwright = match config.runner_projects.playwright.as_deref() {
        Some(prepared) => prepared,
        None => {
            standalone = NamedProjects::load(
                root,
                config,
                TestRunner::Playwright,
                &snapshot.paths_for(root),
            );
            &standalone
        }
    };
    super::selected_files::run_parallel_rule_applications(config, RULE_ID, &|rule| {
        let opts: Options = rule.try_rule_options()?;
        let (mut files, target_roots) =
            super::selected_files::selected_rule_files_with_roots(root, config, rule, all_files)?;
        if files.is_empty() {
            return Ok(Vec::new());
        }
        let projects: Vec<VitestProject> = vitest_projects(root, config, &opts, catalog)?
            .into_iter()
            .map(to_vitest_project)
            .collect();
        let candidate = no_mistakes_rules_testing::vitest_project_mapping::test_candidate(&opts);
        files.retain(|file| {
            let rel = relative_slash_path(root, file);
            candidate(&rel) && !playwright.owns(&rel) && !imports_playwright_test(facts, file)
        });
        scan_projects(root, &opts, &files, &target_roots, &projects)
    })
}

fn imports_playwright_test(facts: Option<&CheckFactMap>, file: &Path) -> bool {
    facts
        .and_then(|facts| facts.get_ts_facts(file))
        .is_some_and(|ts| {
            ts.imported_bindings.iter().any(|binding| {
                !binding.is_type_only
                    && binding.specifier == "@playwright/test"
                    && matches!(binding.imported.as_str(), "test" | "default")
            })
        })
}

fn to_vitest_project(project: ConfigProject) -> VitestProject {
    VitestProject {
        include: project.proven_include(),
        name: project.policy_name.unwrap_or_else(|| "default".to_string()),
        explicit: project.config.is_none(),
        scope: project.scope,
        unproven_include: project.unproven_include,
        any_folder: project.any_folder,
        exclude: project.exclude,
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
