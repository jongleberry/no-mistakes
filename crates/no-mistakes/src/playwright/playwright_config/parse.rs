mod recovery;
use super::ast_nav::projects_line;
use super::ast_nav::{default_export_object, project_objects, top_level_object_bindings};
use super::merge::{merge_project, parse_options};
use super::types::{ParsedOptions, PlaywrightConfig};
use crate::playwright::ast;
use anyhow::Result;
use oxc_ast::ast::Program;
use std::path::Path;

mod diagnostic;
pub(super) use diagnostic::Cause;
pub(crate) use diagnostic::UnresolvedProjects;

pub fn parse(source: &str, config_dir: &Path) -> Result<PlaywrightConfig> {
    parse_from_path(source, Path::new("playwright.config.ts"), config_dir)
}

pub fn parse_from_path(source: &str, path: &Path, config_dir: &Path) -> Result<PlaywrightConfig> {
    let (config, failures) = parse_partial(source, path, config_dir)?;
    failures
        .into_iter()
        .next()
        .map_or(Ok(config), |(_, error)| Err(error))
}

pub(super) type ProjectFailures = Vec<(Option<String>, anyhow::Error)>;
pub(super) fn parse_partial(
    source: &str,
    path: &Path,
    config_dir: &Path,
) -> Result<(PlaywrightConfig, ProjectFailures)> {
    parse_selection(source, path, config_dir, None, true)
}

pub(super) fn parse_selection(
    source: &str,
    path: &Path,
    config_dir: &Path,
    graph: Option<(&super::GraphProjects<'_>, Option<&str>)>,
    unfiltered_single: bool,
) -> Result<(PlaywrightConfig, ProjectFailures)> {
    ast::with_program(path, source, |program, source| {
        parse_program_partial(program, source, path, config_dir, graph, unfiltered_single)
    })?
}

fn parse_program_partial(
    program: &Program<'_>,
    source: &str,
    path: &Path,
    config_dir: &Path,
    graph: Option<(&super::GraphProjects<'_>, Option<&str>)>,
    unfiltered_single: bool,
) -> Result<(PlaywrightConfig, ProjectFailures)> {
    let mut bindings = top_level_object_bindings(program);
    let empty = || PlaywrightConfig {
        name: None,
        projects: Vec::new(),
    };
    let Some((root_object, merged)) = default_export_object(program, &bindings) else {
        if let Some(line) = super::imported_default_line(program, &bindings, source) {
            let error = UnresolvedProjects(path.to_owned(), line, Cause::Import);
            return Ok((empty(), vec![(None, error.into())]));
        }
        let mut config = empty();
        config
            .projects
            .push(merge_project(config_dir, &ParsedOptions::default(), None));
        return Ok((config, Vec::new()));
    };
    let unresolved =
        |cause| UnresolvedProjects(path.to_owned(), projects_line(root_object, source), cause);
    let (lost, opaque_name) = super::writes::filter_writes(program, &mut bindings, false);
    let invalid = merged
        .then_some(Cause::Merged)
        .or_else(|| lost.map(Cause::Mutation))
        .or_else(|| (opaque_name && !unfiltered_single).then_some(Cause::Wrapper));
    if let Some(cause) = invalid {
        // Recovery from the initializer would reintroduce stale projects.
        let mut config = empty();
        config.name = super::partial_identity::stable_name(program, source);
        return Ok((config, vec![(None, unresolved(cause).into())]));
    }
    let mut root_options = match parse_options(root_object, source, path, &bindings) {
        Err(_) if opaque_name => {
            return Ok((empty(), vec![(None, unresolved(Cause::Directory).into())]))
        }
        result => result?,
    };
    if opaque_name {
        root_options.name = None;
        root_options.uncertain_config_line = Some(projects_line(root_object, source));
    }
    if graph
        .and_then(|(_, selected)| selected)
        .zip(root_options.name.as_deref())
        .is_some_and(|(want, name)| want != name)
    {
        return Ok((
            PlaywrightConfig {
                name: root_options.name,
                projects: Vec::new(),
            },
            Vec::new(),
        ));
    }
    let mut project_objects = project_objects(root_object, &bindings, graph.is_some());
    if graph.is_some() && super::ast_nav::may_override_selection(root_object) {
        // A spread or computed key can replace even a literal project list.
        project_objects.push(None);
    }
    let unknown_dir = |object| {
        matches!(
            super::ast_nav::lookup(object, &bindings, "testDir"),
            super::ast_nav::Property::Unknown(_)
        )
    };
    let root_unknown = unknown_dir(root_object);
    let default_dir_unknown = project_objects.is_empty() && root_unknown;
    if default_dir_unknown {
        project_objects.push(None);
    }
    if project_objects.is_empty() {
        return Ok((
            PlaywrightConfig {
                name: root_options.name.clone(),
                projects: vec![merge_project(config_dir, &root_options, None)?],
            },
            Vec::new(),
        ));
    }

    // A shared failure disables the config as a whole when every project inherits it.
    if root_options.directory_error.is_some()
        && project_objects.iter().all(|object| {
            object.is_some_and(|object| {
                matches!(
                    super::ast_nav::effective(object, "testDir", &bindings),
                    super::ast_nav::Effective::Missing
                )
            })
        })
    {
        ParsedOptions::default().validate_directory(&root_options)?;
    }
    let mut projects = Vec::new();
    let mut failures = ProjectFailures::new();
    // A resolved list can still inherit an obscured directory, including
    // when the list is empty and Playwright creates a default project.
    root_options.directory_unknown = root_unknown
        && matches!(
            super::ast_nav::lookup(root_object, &bindings, "projects"),
            super::ast_nav::Property::Value(..)
        );
    for project_object in project_objects {
        let Some(project_object) = project_object else {
            if !failures
                .iter()
                .any(|(_, error)| error.is::<UnresolvedProjects>())
            {
                let cause = if default_dir_unknown {
                    Cause::Directory
                } else {
                    Cause::List
                };
                failures.push((None, unresolved(cause).into()));
            }
            continue;
        };
        match parse_options(project_object, source, path, &bindings) {
            Ok(options)
                if options.test_dir.is_none() && (root_unknown || unknown_dir(project_object)) =>
            {
                failures.push((options.name, unresolved(Cause::Directory).into()));
            }
            Ok(options) => projects.push(merge_project(config_dir, &root_options, Some(options))),
            Err(_) if opaque_name => failures.push((None, unresolved(Cause::Directory).into())),
            Err(error) => {
                let name = super::ast_nav::property_expression(project_object, "name")
                    .and_then(|value| super::literals::optional_string(value, source));
                failures.push((name, error));
            }
        }
    }
    if let Some((graph, _)) =
        graph.filter(|_| failures.iter().any(|(_, e)| e.is::<UnresolvedProjects>()))
    {
        let (recovered, complete) = graph.resolve(
            program,
            root_object,
            source,
            path,
            config_dir,
            &mut root_options,
        )?;
        recovery::apply(
            config_dir,
            &root_options,
            &mut projects,
            &mut failures,
            recovered,
            complete,
        );
    }
    Ok((
        PlaywrightConfig {
            name: root_options.name,
            projects,
        },
        failures,
    ))
}
