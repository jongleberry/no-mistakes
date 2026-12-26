use super::shared;
use crate::codebase::playwright_facts::test_patterns::Patterns;
use crate::codebase::playwright_hooks::UnresolvedPlaywrightCause;
use crate::codebase::ts_resolver::ImportResolution;
use crate::playwright::playwright_config::imported_default_line;
use anyhow::Result;
use oxc_ast::ast::Program;
use oxc_span::GetSpan;
use std::path::{Path, PathBuf};
mod patterns;
mod project_arrays;
mod projects;
mod setup;
#[cfg(test)]
pub(in crate::integration_tests) mod tests;

#[derive(Default)]
pub(in crate::integration_tests) struct ParsedPlaywrightConfig {
    pub(in crate::integration_tests) setups:
        Vec<crate::integration_tests::types::VitestSetupDependency>,
    projects: Vec<PlaywrightProject>,
    names_complete: bool,
}

use patterns::PlaywrightProject;
mod browser_setting;
pub(crate) use browser_setting::BrowserSetting;

#[derive(Default, Clone)]
pub(crate) struct Options {
    deadlines: crate::integration_tests::types::DeclaredDeadlines,
    list_entry: project_arrays::Entry,
    storage_state: browser_setting::Storage,
    pub(crate) base_url: Option<BrowserSetting>,
    pub(crate) test_id_attribute: Option<BrowserSetting>,
    pub(crate) browser_use: Option<(BrowserSetting, BrowserSetting)>,
    dependencies: Option<Vec<Option<String>>>,
    name_unresolved: bool,
    pub(crate) name: Option<String>,
    pub(crate) test_dir: Option<String>,
    directory_error: Option<String>,
    pub(crate) directory_accessor: Option<PathBuf>,
    pub(crate) directory_unknown: bool,
    // An explicit undefined clears an earlier spread but inherits the root matcher.
    test_match_defined: bool,
    test_ignore_defined: bool,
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
            crate::integration_tests::runner_config::record_unresolved_projects(
                path,
                line,
                UnresolvedPlaywrightCause::Import,
            );
        }
        return Ok(ParsedPlaywrightConfig::default());
    };
    let mut parsed = ParsedPlaywrightConfig {
        setups: setup::dependencies(root_object, &bindings, source, path),
        ..Default::default()
    };
    let (root_options, unproved_binding, uncertain) =
        project_arrays::root_options(program, root_object, source, path, resolver)?;
    let (project_options, unresolved) =
        project_arrays::resolve(program, root_object, source, path, resolver)?;
    if let Some((line, cause)) = unresolved {
        crate::integration_tests::runner_config::record_unresolved_projects(path, line, cause);
    }
    let merge =
        |project, known: bool| merge_project(config_dir, &root_options, project, !known, uncertain);
    let mut any_unknown_dir = false;
    if project_options.is_empty() {
        let known = projects::effective_directory_known(
            &Options::default(),
            &root_options,
            policy,
            &mut any_unknown_dir,
        )?;
        if any_unknown_dir && unresolved.is_none() {
            projects::record_unknown_directory(path, root_object, source);
        }
        parsed.projects.push(merge(None, known));
        return Ok(parsed);
    }
    parsed.names_complete =
        !uncertain && unresolved.is_none() && patterns::literal_names(root_object);
    for mut project_options in project_options {
        let known = projects::effective_directory_known(
            &project_options,
            &root_options,
            policy,
            &mut any_unknown_dir,
        )?;
        if unproved_binding {
            super::deadlines::unproved_case(
                &mut project_options.deadlines,
                path,
                root_object.span(),
            );
        }
        parsed.projects.push(merge(Some(project_options), known));
    }
    if any_unknown_dir && unresolved.is_none() {
        projects::record_unknown_directory(path, root_object, source);
    }
    Ok(parsed)
}

fn merge_project(
    config_dir: &Path,
    root: &Options,
    project: Option<Options>,
    directory_unknown: bool,
    unproved_binding: bool,
) -> PlaywrightProject {
    let has_project = project.is_some();
    let project = project.unwrap_or_default();
    let preserve = directory_unknown || !project.name_unresolved;
    let runner_project_arg = project.name.clone().filter(|_| preserve);
    let mut deadlines = if has_project { &project } else { root }.deadlines.clone();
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
    let (test_match, test_ignore) = patterns::effective(
        root,
        project.test_match,
        project.test_ignore,
        directory_unknown,
        unproved_binding,
    );
    PlaywrightProject {
        dependencies: project.dependencies.unwrap_or_default(),
        policy_name: project.name.or_else(|| root.name.clone()),
        runner_project_arg,
        storage_state: project.storage_state.effective(&root.storage_state),
        deadlines,
        config_dir: config_dir.to_path_buf(),
        test_dir: project
            .test_dir
            .or_else(|| root.test_dir.clone())
            .unwrap_or_else(|| ".".to_string()),
        test_match,
        test_ignore,
        directory_unknown,
    }
}
pub(crate) struct GraphProjectOptions {
    pub(crate) projects: Vec<Options>,
    pub(crate) unresolved: Option<(u32, UnresolvedPlaywrightCause)>,
    pub(crate) root: Option<Options>,
}

pub(crate) fn graph_project_options(
    program: &Program<'_>,
    object: &oxc_ast::ast::ObjectExpression<'_>,
    source: &str,
    path: &Path,
    resolver: &dyn ImportResolution,
    recover_root: bool,
) -> Result<GraphProjectOptions> {
    let (projects, unresolved) = project_arrays::resolve(program, object, source, path, resolver)?;
    for project in projects.iter().filter(|p| !p.directory_unknown) {
        project.validate_directory()?;
    }
    let root = if recover_root {
        Some(project_arrays::root_options_inner(program, object, source, path, resolver, true)?.0)
    } else {
        None
    };
    Ok(GraphProjectOptions {
        projects,
        unresolved,
        root,
    })
}
