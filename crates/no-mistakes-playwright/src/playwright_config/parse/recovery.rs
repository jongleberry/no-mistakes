use super::super::TestProject;
use super::{
    merge_project, GraphProjectResolver, ParsedOptions, ProjectFailures, UnresolvedProjects,
};
use anyhow::Result;
use oxc_ast::ast::{ObjectExpression, Program};
use std::path::Path;

pub(super) struct RecoveryTarget<'a> {
    pub(super) graph: Option<&'a dyn GraphProjectResolver>,
    pub(super) program: &'a Program<'a>,
    pub(super) root_object: &'a ObjectExpression<'a>,
    pub(super) source: &'a str,
    pub(super) path: &'a Path,
    pub(super) config_dir: &'a Path,
}

pub(super) fn target<'a>(
    graph: Option<(&'a dyn GraphProjectResolver, Option<&str>)>,
    program: &'a Program<'a>,
    root_object: &'a ObjectExpression<'a>,
    source: &'a str,
    path: &'a Path,
    config_dir: &'a Path,
) -> RecoveryTarget<'a> {
    RecoveryTarget {
        graph: graph.map(|(graph, _)| graph),
        program,
        root_object,
        source,
        path,
        config_dir,
    }
}

pub(super) fn recover_root_browser(
    target: &RecoveryTarget<'_>,
    root_options: &mut ParsedOptions,
) -> Result<()> {
    let Some(graph) = target.graph.filter(|_| {
        root_options.base_url.is_unknown() || root_options.test_id_attribute.is_unknown()
    }) else {
        return Ok(());
    };
    let _ = graph.resolve_projects(
        target.program,
        target.root_object,
        target.source,
        target.path,
        target.config_dir,
        root_options,
    )?;
    Ok(())
}

pub(super) fn apply_or_recover(
    target: &RecoveryTarget<'_>,
    root_options: &mut ParsedOptions,
    browser_unknown: bool,
    recover_selection: bool,
    projects: &mut Vec<TestProject>,
    failures: &mut ProjectFailures,
) -> Result<()> {
    let discovery_unresolved =
        recover_selection || failures.iter().any(|(_, e)| e.is::<UnresolvedProjects>());
    let Some(graph) = target
        .graph
        .filter(|_| discovery_unresolved || browser_unknown)
    else {
        return Ok(());
    };
    let resolved = graph.resolve_projects(
        target.program,
        target.root_object,
        target.source,
        target.path,
        target.config_dir,
        root_options,
    )?;
    if discovery_unresolved {
        apply(
            target.path,
            target.config_dir,
            root_options,
            projects,
            failures,
            resolved.projects,
            resolved.unresolved,
        )?;
    } else {
        super::entries::apply_browser_settings(projects, &resolved.projects);
    }
    Ok(())
}

pub(super) fn apply(
    path: &Path,
    config_dir: &Path,
    root_options: &ParsedOptions,
    projects: &mut Vec<TestProject>,
    failures: &mut ProjectFailures,
    recovered: Vec<TestProject>,
    unresolved: Option<(u32, crate::schema::UnresolvedPlaywrightCause)>,
) -> anyhow::Result<()> {
    let complete = unresolved.is_none();
    if complete && (!recovered.is_empty() || !root_options.directory_unknown) {
        failures.retain(|(_, e)| !e.is::<UnresolvedProjects>());
    } else if let Some((line, cause)) = unresolved {
        let preserves_mutation = failures.iter().any(|(_, e)| {
            e.downcast_ref::<UnresolvedProjects>().is_some_and(|u| {
                matches!(
                    u.2,
                    super::Cause::MutationWrite | super::Cause::MutationCall
                )
            })
        });
        if !preserves_mutation {
            failures.retain(|(_, e)| !e.is::<UnresolvedProjects>());
            failures.push((
                None,
                UnresolvedProjects(path.to_owned(), line, cause).into(),
            ));
        }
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
    error: impl FnOnce() -> anyhow::Error,
) {
    if !failures
        .iter()
        .any(|(_, error)| error.is::<UnresolvedProjects>())
    {
        failures.push((None, error()));
    }
}
