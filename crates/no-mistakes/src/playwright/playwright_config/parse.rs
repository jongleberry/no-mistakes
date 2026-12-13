use super::ast_nav::{default_export_object, project_objects, top_level_object_bindings};
use super::merge::{merge_project, parse_options};
use super::types::{ParsedOptions, PlaywrightConfig};
use crate::playwright::ast;
use anyhow::Result;
use oxc_ast::ast::Program;
use std::path::Path;

#[derive(Debug)]
pub(crate) struct UnresolvedProjects(std::path::PathBuf, pub(super) u32);

impl std::fmt::Display for UnresolvedProjects {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}: cannot determine Playwright projects. Use an inline array of project objects.",
            self.0.display()
        )
    }
}

impl std::error::Error for UnresolvedProjects {}

pub fn parse(source: &str, config_dir: &Path) -> Result<PlaywrightConfig> {
    parse_from_path(source, Path::new("playwright.config.ts"), config_dir)
}

pub fn parse_from_path(source: &str, path: &Path, config_dir: &Path) -> Result<PlaywrightConfig> {
    ast::with_program(path, source, |program, source| {
        parse_program(program, source, path, config_dir)
    })?
}

fn parse_program(
    program: &Program<'_>,
    source: &str,
    path: &Path,
    config_dir: &Path,
) -> Result<PlaywrightConfig> {
    let (config, failures) = parse_program_partial(program, source, path, config_dir, None)?;
    if let Some((_, error)) = failures.into_iter().next() {
        return Err(error);
    }
    Ok(config)
}

pub(super) type ProjectFailures = Vec<(Option<String>, anyhow::Error)>;
pub(super) fn parse_partial(
    source: &str,
    path: &Path,
    config_dir: &Path,
) -> Result<(PlaywrightConfig, ProjectFailures)> {
    parse_selection(source, path, config_dir, None)
}

pub(super) fn parse_selection(
    source: &str,
    path: &Path,
    config_dir: &Path,
    graph: Option<(&super::GraphProjects<'_>, Option<&str>)>,
) -> Result<(PlaywrightConfig, ProjectFailures)> {
    ast::with_program(path, source, |program, source| {
        parse_program_partial(program, source, path, config_dir, graph)
    })?
}

fn parse_program_partial(
    program: &Program<'_>,
    source: &str,
    path: &Path,
    config_dir: &Path,
    graph: Option<(&super::GraphProjects<'_>, Option<&str>)>,
) -> Result<(PlaywrightConfig, ProjectFailures)> {
    let bindings = top_level_object_bindings(program);
    let Some(root_object) = default_export_object(program) else {
        return Ok((
            PlaywrightConfig {
                name: None,
                projects: vec![merge_project(config_dir, &ParsedOptions::default(), None)],
            },
            Vec::new(),
        ));
    };
    let root_options = parse_options(root_object, source, path, &bindings)?;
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
    use oxc_ast::ast::ObjectPropertyKind;
    if graph.is_some()
        && root_object
            .properties
            .iter()
            .any(|property| match property {
                ObjectPropertyKind::SpreadProperty(_) => true,
                ObjectPropertyKind::ObjectProperty(p) => p.key.is_computed(),
                ObjectPropertyKind::MethodProperty(p) => p.key.is_computed(),
            })
    {
        // A spread or computed key can replace even a literal project list.
        project_objects.push(None);
    }

    if project_objects.is_empty() {
        return Ok((
            PlaywrightConfig {
                name: root_options.name.clone(),
                projects: vec![merge_project(config_dir, &root_options, None)],
            },
            Vec::new(),
        ));
    }

    let mut projects = Vec::new();
    let mut failures = ProjectFailures::new();
    for project_object in project_objects {
        let Some(project_object) = project_object else {
            if !failures
                .iter()
                .any(|(_, error)| error.is::<UnresolvedProjects>())
            {
                use oxc_span::GetSpan;
                let start = super::ast_nav::property_expression(root_object, "projects")
                    .map_or(root_object.span().start, |value| value.span().start);
                let line = source[..start as usize]
                    .bytes()
                    .filter(|byte| *byte == b'\n')
                    .count() as u32
                    + 1;
                failures.push((None, UnresolvedProjects(path.to_owned(), line).into()));
            }
            continue;
        };
        match parse_options(project_object, source, path, &bindings) {
            Ok(options) => projects.push(merge_project(config_dir, &root_options, Some(options))),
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
            &root_options,
        )?;
        if complete {
            failures.retain(|(_, e)| !e.is::<UnresolvedProjects>());
        }
        // Runner resolution visits the whole list in source order, including
        // literals. Matching by name and globs would collapse distinct regexes.
        if complete || !recovered.is_empty() {
            projects = recovered;
        }
        if projects.is_empty() {
            projects.push(merge_project(config_dir, &root_options, None));
        }
    }
    Ok((
        PlaywrightConfig {
            name: root_options.name,
            projects,
        },
        failures,
    ))
}
