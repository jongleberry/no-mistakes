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
) {
    if complete && (!recovered.is_empty() || !root_options.directory_unknown) {
        failures.retain(|(_, e)| !e.is::<UnresolvedProjects>());
    }
    // Runner resolution visits the whole list in source order, including
    // literals. Matching by name and globs would collapse distinct regexes.
    if complete || !recovered.is_empty() {
        *projects = recovered;
    }
    if projects.is_empty() && !root_options.directory_unknown && complete {
        projects.push(merge_project(config_dir, root_options, None));
    }
}
