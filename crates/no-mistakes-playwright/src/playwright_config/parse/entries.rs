use super::super::TestProject;
use super::{
    merge_project, parse_options, Cause, DeviceNames, ParsedOptions, ProjectFailures,
    UnresolvedProjects,
};
use oxc_ast::ast::{Expression, ObjectExpression};
use std::collections::BTreeMap;
use std::path::Path;

pub(super) struct ProjectLoopInputs<'a> {
    pub(super) source: &'a str,
    pub(super) path: &'a Path,
    pub(super) config_dir: &'a Path,
    pub(super) bindings: &'a BTreeMap<String, &'a Expression<'a>>,
    pub(super) devices: &'a DeviceNames,
    pub(super) root_options: &'a ParsedOptions,
    pub(super) root_unknown: bool,
    pub(super) missing_error: &'a dyn Fn() -> anyhow::Error,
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
            super::recovery::record_missing(&mut failures, inputs.missing_error);
            continue;
        };
        let unknown_dir = || {
            matches!(
                super::super::ast_nav::lookup(project_object, inputs.bindings, "testDir"),
                super::super::ast_nav::Property::Unknown(_)
            )
        };
        let options = parse_options(
            project_object,
            inputs.source,
            inputs.path,
            inputs.bindings,
            inputs.devices,
        );
        match options {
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

pub(super) fn apply_browser_settings(projects: &mut [TestProject], recovered: &[TestProject]) {
    for project in projects.iter_mut() {
        let mut matches = recovered.iter().filter(|rec| {
            rec.name == project.name
                && rec.test_dir == project.test_dir
                && rec.test_match == project.test_match
                && rec.test_ignore == project.test_ignore
        });
        if let (Some(rec), None) = (matches.next(), matches.next()) {
            copy_missing_browser_settings(project, rec);
        }
    }
}

fn copy_missing_browser_settings(project: &mut TestProject, rec: &TestProject) {
    if project.base_url.is_none() {
        project.base_url = rec.base_url.clone();
    }
    if project.test_id_attribute.is_none() {
        project.test_id_attribute = rec.test_id_attribute.clone();
    }
    // The graph reader follows imports, so it decides what is still unread.
    let (base_known, id_known) = (
        project.base_url.is_some(),
        project.test_id_attribute.is_some(),
    );
    project.unreadable_browser_settings = rec
        .unreadable_browser_settings
        .iter()
        .filter(|reading| match reading.key {
            "baseURL" => !base_known,
            _ => !id_known,
        })
        .cloned()
        .collect();
}
