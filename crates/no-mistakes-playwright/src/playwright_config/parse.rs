mod entries;
mod recovery;
use super::ast_nav::{
    default_export_object, lookup, project_objects, projects_line, top_level_object_bindings,
    Property,
};
use super::merge::{merge_project, parse_options, DeviceNames};
use super::types::{ParsedOptions, PlaywrightConfig};
use super::writes::ImportContext;
use crate::ast;
pub(super) use crate::schema::UnresolvedPlaywrightCause as Cause;
use anyhow::Result;
use no_mistakes_ts_analysis::source_access::SourceAccess;
use oxc_ast::ast::Program;
use std::path::Path;

mod diagnostic;
pub use diagnostic::UnresolvedProjects;

pub fn parse(source: &str, config_dir: &Path) -> Result<PlaywrightConfig> {
    parse_from_path(source, Path::new("playwright.config.ts"), config_dir)
}

pub fn parse_from_path(source: &str, path: &Path, config_dir: &Path) -> Result<PlaywrightConfig> {
    parse_from_path_with_sources(source, path, config_dir, None)
}

pub(super) fn parse_from_path_with_sources(
    source: &str,
    path: &Path,
    config_dir: &Path,
    sources: Option<&dyn SourceAccess>,
) -> Result<PlaywrightConfig> {
    let (config, failures) = parse_partial(source, path, config_dir, sources)?;
    failures
        .into_iter()
        .next()
        .map_or(Ok(config), |(_, err)| Err(err))
}

pub use super::types::{GraphProjectResolver, ProjectFailures, RecoveredProjects};

pub fn parse_partial(
    source: &str,
    path: &Path,
    config_dir: &Path,
    sources: Option<&dyn SourceAccess>,
) -> Result<(PlaywrightConfig, ProjectFailures)> {
    parse_selection(source, path, config_dir, sources, None, true)
}

pub fn parse_selection(
    source: &str,
    path: &Path,
    config_dir: &Path,
    sources: Option<&dyn SourceAccess>,
    graph: Option<(&dyn GraphProjectResolver, Option<&str>)>,
    unfiltered_single: bool,
) -> Result<(PlaywrightConfig, ProjectFailures)> {
    ast::with_program(path, source, |program, source| {
        parse_program_partial(
            program,
            source,
            path,
            config_dir,
            sources,
            graph,
            unfiltered_single,
        )
    })?
}

fn parse_program_partial(
    program: &Program<'_>,
    source: &str,
    path: &Path,
    config_dir: &Path,
    sources: Option<&dyn SourceAccess>,
    graph: Option<(&dyn GraphProjectResolver, Option<&str>)>,
    unfiltered_single: bool,
) -> Result<(PlaywrightConfig, ProjectFailures)> {
    let mut bindings = top_level_object_bindings(program);
    let empty = || PlaywrightConfig {
        name: None,
        projects: Vec::new(),
    };
    let Some((root_object, merged)) = default_export_object(program, &bindings) else {
        let line = super::imported_default_line(program, &bindings, source);
        return recovery::missing_export(path, config_dir, line);
    };
    let line = projects_line(root_object, source);
    let unresolved = |cause| UnresolvedProjects(path.to_owned(), line, cause);
    let imports = Some(ImportContext { path, sources });
    let filter = super::writes::filter_writes_in_file(program, &mut bindings, false, imports);
    let opaque_name = filter.opaque;
    let invalid = merged
        .then_some(if opaque_name {
            Cause::HelperArguments
        } else {
            Cause::Merged
        })
        .or_else(|| filter.lost.map(Cause::from))
        .or_else(|| (opaque_name && !unfiltered_single).then_some(Cause::Wrapper));
    if let Some(cause) = invalid {
        // Recovery from the initializer would reintroduce stale projects.
        let mut config = empty();
        config.name = super::partial_identity::stable_name(program, source, imports);
        return Ok((config, vec![(None, unresolved(cause).into())]));
    }
    let devices = DeviceNames::from_program(program);
    let mut root_options = parse_options(root_object, source, path, &bindings, &devices)?;
    if opaque_name {
        if root_options.directory_error.is_some() || root_options.directory_accessor.is_some() {
            return Ok((empty(), vec![(None, unresolved(Cause::Directory).into())]));
        }
        root_options.uncertain_config_name = root_options.name.take();
        root_options.uncertain_config_line = Some(line);
    }
    if graph
        .and_then(|(_, selected)| selected)
        .zip(root_options.name.as_deref())
        .is_some_and(|(want, name)| want != name)
    {
        let mut config = empty();
        config.name = root_options.name;
        return Ok((config, Vec::new()));
    }
    let (mut project_objects, lookup_info) =
        project_objects(root_object, &bindings, graph.is_some());
    // Ordered lookup already identifies unknown lists. Earlier spreads can
    // still supply inherited filters, so resolve them without inventing a project.
    let recover_selection = graph.is_some() && super::ast_nav::may_override_selection(root_object);
    let directory = lookup(root_object, &bindings, "testDir");
    let root_unknown = matches!(directory, Property::Unknown(_));
    let default_dir_unknown = project_objects.is_empty() && root_unknown;
    if default_dir_unknown {
        project_objects.push(None);
    }
    let target = recovery::target(graph, program, root_object, source, path, config_dir);
    if project_objects.is_empty() && !recover_selection {
        recovery::recover_root_browser(&target, &mut root_options)?;
        return Ok((
            PlaywrightConfig {
                name: root_options.name.clone(),
                projects: vec![merge_project(config_dir, &root_options, None)?],
            },
            Vec::new(),
        ));
    }
    recovery::validate_shared(&root_options, &project_objects, &bindings)?;
    // A resolved list can still inherit an obscured directory, including
    // when the list is empty and Playwright creates a default project.
    root_options.directory_unknown = root_unknown
        && matches!(
            lookup(root_object, &bindings, "projects"),
            Property::Value(..)
        );
    let missing_error = || {
        diagnostic::list_or_directory_error(
            path,
            default_dir_unknown,
            root_object,
            &bindings,
            source,
            lookup_info.as_ref(),
            &filter.invalidated,
        )
    };
    let (mut projects, mut failures, browser_unknown) = entries::collect_project_entries(
        project_objects,
        &entries::ProjectLoopInputs {
            source,
            path,
            config_dir,
            bindings: &bindings,
            devices: &devices,
            root_options: &root_options,
            root_unknown,
            missing_error: &missing_error,
            opaque_name,
            graph: graph.is_some(),
            projects_line: line,
        },
    );
    recovery::apply_or_recover(
        &target,
        &mut root_options,
        browser_unknown,
        recover_selection,
        &mut projects,
        &mut failures,
    )?;
    Ok((
        PlaywrightConfig {
            name: root_options.name,
            projects,
        },
        failures,
    ))
}
