use super::DotnetFactMap;
use std::path::Path;

pub(crate) fn project_compiles_file(
    facts: &DotnetFactMap,
    project_path: &Path,
    target: &Path,
) -> bool {
    facts.projects.get(project_path).is_some_and(|project| {
        project.uncertain_removed_files.contains(target)
            || (project.compile_files.contains(target)
                && (!project.speculative_files.contains(target)
                    // MSBuild evaluated this project but no one
                    // framework of it, so a doubt about a file must
                    // not cut its own link to it.
                    || project.without_framework
                    || facts
                        .files
                        .get(target)
                        .and_then(|file| file.project.as_deref())
                        == Some(project_path)))
    })
}
