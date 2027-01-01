use anyhow::Result;
use no_mistakes_core::codebase::testing_analysis::integration::WrittenPatterns;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_core::integration_tests::types::{ConfigProject, Framework};
use std::path::{Path, PathBuf};

mod path_patterns;
mod projects;
use super::build_globset;
use path_patterns::{append_project_globs, append_rule_globs};
pub(super) use projects::{sibling_bun, BunSelection};

#[derive(Default)]
pub(super) struct PreparedTargets {
    pub(super) written: WrittenPatterns,
    pub(super) includes: Vec<String>,
    /// Files of the `projects` of entries that name no files of their own. They
    /// narrow the test files and never make a file a test file.
    pub(super) project_scope: Vec<String>,
    pub(super) excludes: Vec<String>,
    pub(super) executions: Vec<ExecutionGlobs>,
    playwright: Vec<ConfigProject>,
}

pub(super) struct ExecutionGlobs {
    pub(super) framework: Framework,
    pub(super) filter: super::TestFilter,
}

impl PreparedTargets {
    pub(super) fn playwright_setup_data(&self) -> Result<Vec<super::ConfigSetupData>> {
        self.playwright
            .iter()
            .cloned()
            .map(|project| {
                Ok(super::ConfigSetupData {
                    aliases: None,
                    workspace: false,
                    filter: super::TestFilter {
                        alternatives: Vec::new(),
                        include: build_globset(&project.include)?,
                        include_regex: Vec::new(),
                        exclude: build_globset(&project.exclude)?,
                        required: None,
                    },
                    setup_files: Vec::new(),
                    explicit_project: false,
                    runner: super::discovery::Runner::Playwright,
                    project_name: project.policy_name,
                    unproven: false,
                })
            })
            .collect()
    }
}

pub(super) fn prepare(
    root: &Path,
    config: &NoMistakesConfig,
    prepared: Option<(
        &[PathBuf],
        &no_mistakes_core::codebase::check_facts::RunnerConfigFacts,
    )>,
) -> Result<PreparedTargets> {
    let mut includes = Vec::new();
    let mut project_scope = Vec::new();
    let mut excludes = Vec::new();
    let mut executions = Vec::new();
    let rules = config.rule_applications(super::super::RULE_ID);
    let bun_projects = projects::bun(root, config, &rules);
    let vitest_project_names = rules
        .iter()
        .flat_map(|rule| rule.tests.vitest.iter())
        .collect::<Vec<_>>();
    let playwright_project_names = rules
        .iter()
        .flat_map(|rule| rule.tests.playwright.iter())
        .collect::<Vec<_>>();
    let vitest_projects = projects::load(
        root,
        Framework::Vitest,
        config.tests.vitest.configs.as_ref(),
        &config.tests.vitest.projects,
        &config.tests.vitest.working_directories,
        &vitest_project_names,
        prepared,
    )?;
    let playwright_projects =
        if prepared.is_some() && super::SelectedRunners::for_config(config).includes_all() {
            projects::load_all(
                root,
                Framework::Playwright,
                config.tests.playwright.configs.as_ref(),
                &config.tests.playwright.projects,
                prepared,
            )
        } else {
            projects::load(
                root,
                Framework::Playwright,
                config.tests.playwright.configs.as_ref(),
                &config.tests.playwright.projects,
                &config.tests.vitest.working_directories,
                &playwright_project_names,
                prepared,
            )
        }?;
    for rule in rules {
        let has_test_targets = !rule.tests.bun.is_empty()
            || !rule.tests.vitest.is_empty()
            || !rule.tests.playwright.is_empty();
        let mut rule_includes = Vec::new();
        append_rule_globs(config, rule, &mut rule_includes, &mut excludes);
        let mut scope = Vec::new();
        if has_test_targets {
            if rule.projects.is_empty() {
                scope.extend(rule.include.iter().cloned());
            } else {
                for project_name in &rule.projects {
                    append_project_globs(config, rule, project_name, &mut scope, &mut excludes);
                }
                if scope.is_empty() {
                    scope.extend(rule.include.iter().cloned());
                }
            }
        } else {
            includes.extend(rule_includes);
        }
        for (framework, names, projects) in [
            (Framework::Bun, &rule.tests.bun, &bun_projects),
            (Framework::Vitest, &rule.tests.vitest, &vitest_projects),
            (
                Framework::Playwright,
                &rule.tests.playwright,
                &playwright_projects,
            ),
        ] {
            for name in names {
                append_test_project_globs(framework, name, projects, &scope, &mut executions)?;
            }
        }
        if !has_test_targets {
            let selected = if rule.include.is_empty() {
                &mut project_scope
            } else {
                &mut includes
            };
            for project_name in &rule.projects {
                append_project_globs(config, rule, project_name, selected, &mut excludes);
            }
        }
    }
    includes.sort();
    includes.dedup();
    excludes.sort();
    excludes.dedup();
    Ok(PreparedTargets {
        written: Default::default(),
        includes,
        project_scope,
        excludes,
        executions,
        playwright: playwright_projects,
    })
}

fn append_test_project_globs(
    framework: Framework,
    project_name: &str,
    projects: &[ConfigProject],
    scope: &[String],
    executions: &mut Vec<ExecutionGlobs>,
) -> Result<()> {
    let mut matched = false;
    for project in projects
        .iter()
        .filter(|project| test_project_matches(project, project_name))
    {
        matched = true;
        // An exclusion belongs to this execution only. Another selected
        // project can still execute the same file.
        executions.push(ExecutionGlobs {
            framework,
            filter: super::filter::execution(project, scope)?,
        });
    }
    if !matched {
        anyhow::bail!(
            "test-no-unmocked-dynamic-imports references unknown {} project {project_name}",
            framework.as_str()
        );
    }
    Ok(())
}

fn test_project_matches(project: &ConfigProject, project_name: &str) -> bool {
    project.policy_name.as_deref() == Some(project_name)
        || (project.policy_name.is_none() && project_name == "default")
}
