use super::super::TestProject;
use super::{merge_project, ParsedOptions, ProjectFailures, UnresolvedProjects};
use std::path::Path;

pub(super) fn apply(
    config_dir: &Path,
    root_options: &ParsedOptions,
    projects: &mut Vec<TestProject>,
    failures: &mut ProjectFailures,
    recovered: Vec<TestProject>,
    complete: bool,
) -> anyhow::Result<()> {
    if complete && (!recovered.is_empty() || !root_options.directory_unknown) {
        failures.retain(|(_, e)| !e.is::<UnresolvedProjects>());
    }
    // Runner resolution visits the whole list in source order, including
    // literals. Matching by name and globs would collapse distinct regexes.
    if complete || !recovered.is_empty() {
        *projects = recovered;
    }
    if projects.is_empty() && !root_options.directory_unknown && complete {
        projects.push(merge_project(config_dir, root_options, None)?);
    }
    Ok(())
}

pub(super) fn validate_shared<'a>(
    root_options: &ParsedOptions,
    project_objects: &[Option<&'a oxc_ast::ast::ObjectExpression<'a>>],
    bindings: &std::collections::BTreeMap<String, &'a oxc_ast::ast::Expression<'a>>,
) -> anyhow::Result<()> {
    if root_options.directory_error.is_some()
        && project_objects.iter().all(|o| {
            o.is_some_and(|o| {
                matches!(
                    super::super::ast_nav::lookup(o, bindings, "testDir"),
                    super::super::ast_nav::Property::Absent
                )
            })
        })
    {
        ParsedOptions::default().validate_directory(root_options)?;
    }
    Ok(())
}

pub(super) fn missing_export(
    path: &Path,
    config_dir: &Path,
    imported_line: Option<u32>,
) -> anyhow::Result<(super::PlaywrightConfig, ProjectFailures)> {
    let mut config = super::PlaywrightConfig {
        name: None,
        projects: Vec::new(),
    };
    if let Some(line) = imported_line {
        let error = UnresolvedProjects(path.to_owned(), line, super::Cause::Import);
        return Ok((config, vec![(None, error.into())]));
    }
    config
        .projects
        .push(merge_project(config_dir, &ParsedOptions::default(), None)?);
    Ok((config, Vec::new()))
}

// Multiple opaque entries share one diagnostic for the project list.
pub(super) fn record_missing(
    failures: &mut ProjectFailures,
    error: impl FnOnce() -> UnresolvedProjects,
) {
    if !failures
        .iter()
        .any(|(_, error)| error.is::<UnresolvedProjects>())
    {
        failures.push((None, error().into()));
    }
}
