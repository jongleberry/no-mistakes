use super::shared;
use crate::codebase::playwright_facts::test_patterns::Patterns;
use crate::codebase::ts_resolver::ImportResolution;
use crate::playwright::playwright_config::imported_default_line;
use anyhow::Result;
use oxc_ast::ast::Program;
use oxc_span::GetSpan;
use std::path::{Path, PathBuf};
mod patterns;
mod project_arrays;
mod projects;
#[cfg(test)]
pub(in crate::integration_tests) mod tests;

const DEFAULT_TEST_MATCH: &[&str] = &[
    "**/*.spec.ts",
    "**/*.spec.tsx",
    "**/*.spec.js",
    "**/*.spec.jsx",
    "**/*.spec.mts",
    "**/*.spec.cts",
    "**/*.spec.mjs",
    "**/*.spec.cjs",
    "**/*.test.ts",
    "**/*.test.tsx",
    "**/*.test.js",
    "**/*.test.jsx",
    "**/*.test.mts",
    "**/*.test.cts",
    "**/*.test.mjs",
    "**/*.test.cjs",
];

pub(in crate::integration_tests) struct ParsedPlaywrightConfig {
    projects: Vec<PlaywrightProject>,
}

pub(in crate::integration_tests) struct PlaywrightProject {
    policy_name: Option<String>,
    runner_project_arg: Option<String>,
    config_dir: PathBuf,
    test_dir: String,
    test_match: Patterns,
    test_ignore: Patterns,
    deadlines: crate::integration_tests::types::DeclaredDeadlines,
}

mod browser_setting;
pub(crate) use browser_setting::BrowserSetting;

#[derive(Default, Clone)]
pub(crate) struct Options {
    deadlines: crate::integration_tests::types::DeclaredDeadlines,
    list_entry: project_arrays::Entry,
    pub(crate) base_url: Option<BrowserSetting>,
    pub(crate) test_id_attribute: Option<BrowserSetting>,
    pub(crate) browser_use: Option<(BrowserSetting, BrowserSetting)>,
    pub(crate) name: Option<String>,
    pub(crate) test_dir: Option<String>,
    directory_error: Option<String>,
    pub(crate) directory_accessor: Option<PathBuf>,
    pub(crate) directory_unknown: bool,
    pub(crate) test_match: Option<Patterns>,
    pub(crate) test_ignore: Option<Patterns>,
}

pub(in crate::integration_tests) fn parse_program_with_resolver(
    program: &Program<'_>,
    source: &str,
    path: &Path,
    config_dir: &Path,
    resolver: &dyn ImportResolution,
    policy: crate::integration_tests::project_config::DirectoryPolicy<'_>,
) -> Result<ParsedPlaywrightConfig> {
    let bindings = shared::top_level_object_bindings(program);
    let Some(root_object) = shared::default_export_object(program, &bindings) else {
        // A missing import is an unresolved selection, not a default project.
        if let Some(line) = imported_default_line(program, &bindings, source) {
            crate::integration_tests::runner_config::record_unresolved_projects(path, line);
        }
        return Ok(ParsedPlaywrightConfig {
            projects: Vec::new(),
        });
    };
    let (root_options, unproved_binding) =
        project_arrays::root_options(program, root_object, source, path, resolver)?;
    let (project_options, complete) =
        project_arrays::resolve(program, root_object, source, path, resolver)?;
    if !complete {
        let line = projects::project_line(root_object, source);
        crate::integration_tests::runner_config::record_unresolved_projects(path, line);
    }
    if project_options.is_empty() {
        return Ok(ParsedPlaywrightConfig {
            projects: root_options
                .directory_known(policy)?
                .then(|| merge_project(config_dir, &root_options, None))
                .into_iter()
                .collect(),
        });
    }
    let mut projects = Vec::new();
    for mut project_options in project_options {
        if !project_options.directory_known(policy)?
            || (project_options.test_dir.is_none() && !root_options.directory_known(policy)?)
        {
            continue;
        }
        if unproved_binding {
            super::deadlines::unproved_case(
                &mut project_options.deadlines,
                path,
                root_object.span(),
            );
        }
        projects.push(merge_project(
            config_dir,
            &root_options,
            Some(project_options),
        ));
    }
    Ok(ParsedPlaywrightConfig { projects })
}

fn merge_project(config_dir: &Path, root: &Options, project: Option<Options>) -> PlaywrightProject {
    let has_project = project.is_some();
    let project = project.unwrap_or_default();
    let runner_project_arg = project.name.clone();
    let mut deadlines = if has_project {
        project.deadlines.clone()
    } else {
        root.deadlines.clone()
    };
    if has_project {
        let path = root
            .deadlines
            .case
            .as_ref()
            .map(|declaration| declaration.path.clone())
            .unwrap_or_default();
        deadlines.inherit_missing(
            &root.deadlines,
            crate::integration_tests::types::DeadlineInheritance {
                path,
                project: project.name.clone(),
            },
        );
    }
    PlaywrightProject {
        policy_name: project.name.or_else(|| root.name.clone()),
        runner_project_arg,
        deadlines,
        config_dir: config_dir.to_path_buf(),
        test_dir: project
            .test_dir
            .or_else(|| root.test_dir.clone())
            .unwrap_or_else(|| ".".to_string()),
        test_match: project
            .test_match
            .or_else(|| root.test_match.clone())
            .unwrap_or_else(default_test_match),
        test_ignore: combine(root.test_ignore.clone(), project.test_ignore),
    }
}

fn default_test_match() -> Patterns {
    Patterns {
        globs: DEFAULT_TEST_MATCH
            .iter()
            .map(|glob| glob.to_string())
            .collect(),
        ..Default::default()
    }
}

fn combine(left: Option<Patterns>, right: Option<Patterns>) -> Patterns {
    let mut values = left.unwrap_or_default();
    values.extend(right.unwrap_or_default());
    values
}

pub(crate) fn graph_project_options(
    program: &Program<'_>,
    object: &oxc_ast::ast::ObjectExpression<'_>,
    source: &str,
    path: &Path,
    resolver: &dyn ImportResolution,
    recover_root: bool,
) -> Result<(Vec<Options>, bool, Option<Options>)> {
    let (projects, complete) = project_arrays::resolve(program, object, source, path, resolver)?;
    for project in projects.iter().filter(|p| !p.directory_unknown) {
        project.validate_directory()?;
    }
    if !recover_root {
        return Ok((projects, complete, None));
    }
    project_arrays::root_options_inner(program, object, source, path, resolver, true)
        .map(|(root, _)| (projects, complete, Some(root)))
}
