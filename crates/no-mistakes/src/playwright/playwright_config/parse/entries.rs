use super::super::TestProject;
use super::{
    merge_project, parse_options, Cause, ParsedOptions, ProjectFailures, UnresolvedProjects,
};
use oxc_ast::ast::{Expression, ObjectExpression};
use std::collections::BTreeMap;
use std::path::Path;

pub(super) struct ProjectLoopInputs<'a> {
    pub(super) source: &'a str,
    pub(super) path: &'a Path,
    pub(super) config_dir: &'a Path,
    pub(super) bindings: &'a BTreeMap<String, &'a Expression<'a>>,
    pub(super) root_options: &'a ParsedOptions,
    pub(super) root_unknown: bool,
    pub(super) default_dir_unknown: bool,
    pub(super) opaque_name: bool,
    pub(super) graph: bool,
    pub(super) projects_line: u32,
}

pub(super) fn collect_project_entries(
    project_objects: Vec<Option<&ObjectExpression<'_>>>,
    inputs: &ProjectLoopInputs<'_>,
) -> (Vec<TestProject>, ProjectFailures, bool) {
    let mut projects = Vec::new();
    let mut failures = ProjectFailures::new();
    let mut browser_unknown = inputs.root_options.base_url.is_unknown()
        || inputs.root_options.test_id_attribute.is_unknown();
    for project_object in project_objects {
        let Some(project_object) = project_object else {
            super::recovery::record_missing(&mut failures, || {
                UnresolvedProjects(
                    inputs.path.to_owned(),
                    inputs.projects_line,
                    Cause::missing_project(inputs.default_dir_unknown),
                )
            });
            continue;
        };
        let unknown_dir = || {
            matches!(
                super::super::ast_nav::lookup(project_object, inputs.bindings, "testDir"),
                super::super::ast_nav::Property::Unknown(_)
            )
        };
        match parse_options(project_object, inputs.source, inputs.path, inputs.bindings) {
            Ok(options)
                if options.needs_directory_recovery(inputs.graph, || {
                    inputs.root_unknown || unknown_dir()
                }) =>
            {
                failures.push((
                    options.name,
                    UnresolvedProjects(
                        inputs.path.to_owned(),
                        inputs.projects_line,
                        Cause::Directory,
                    )
                    .into(),
                ));
            }
            Ok(options) => {
                browser_unknown |=
                    options.base_url.is_unknown() || options.test_id_attribute.is_unknown();
                let name = options.name.clone();
                match merge_project(inputs.config_dir, inputs.root_options, Some(options)) {
                    Ok(project) => projects.push(project),
                    Err(_) if inputs.opaque_name => failures.push((
                        None,
                        UnresolvedProjects(
                            inputs.path.to_owned(),
                            inputs.projects_line,
                            Cause::Directory,
                        )
                        .into(),
                    )),
                    Err(error) => failures.push((name, error)),
                }
            }
            Err(error) => failures.push((None, error)),
        }
    }
    (projects, failures, browser_unknown)
}
