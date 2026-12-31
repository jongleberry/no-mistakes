#[doc(hidden)]
pub fn dotnet_project_scope(
    facts: &crate::codebase::dotnet::DotnetFactMap,
    source_project: &Path,
) -> std::collections::BTreeSet<PathBuf> {
    let mut allowed = std::collections::BTreeSet::from([source_project.to_path_buf()]);
    let mut pending = vec![source_project.to_path_buf()];
    while let Some(project) = pending.pop() {
        let Some(project_facts) = facts.projects.get(&project) else {
            continue;
        };
        for reference in &project_facts.project_references {
            if allowed.insert(reference.clone()) {
                pending.push(reference.clone());
            }
        }
    }
    allowed
}

pub(crate) fn dotnet_file_scope(
    facts: &crate::codebase::dotnet::DotnetFactMap,
    file: &crate::codebase::dotnet::DotnetFileFacts,
) -> std::collections::BTreeSet<PathBuf> {
    let mut allowed = std::collections::BTreeSet::new();
    if let Some(project) = &file.project {
        allowed.extend(dotnet_project_scope(facts, project));
    }
    for project in &file.uncertain_resolution_projects {
        if Some(project) != file.project.as_ref() {
            allowed.extend(dotnet_project_scope(facts, project));
        }
    }
    allowed
}

fn scoped_dotnet_target_files(
    facts: &crate::codebase::dotnet::DotnetFactMap,
    targets: &std::collections::BTreeSet<PathBuf>,
    allowed_projects: &std::collections::BTreeSet<PathBuf>,
) -> std::collections::BTreeSet<PathBuf> {
    targets
        .iter()
        .filter(|target| {
            allowed_projects.iter().any(|project| {
                facts.projects.get(project).is_some_and(|project_facts| {
                    project_facts.uncertain_removed_files.contains(*target)
                        || (project_facts.compile_files.contains(*target)
                            && (!project_facts.speculative_files.contains(*target)
                                // MSBuild evaluated this project but no one
                                // framework of it, so a doubt about a file must
                                // not cut its own link to it.
                                || project_facts.without_framework
                                || facts
                                    .files
                                    .get(*target)
                                    .and_then(|file| file.project.as_ref())
                                    == Some(project)))
                })
            })
        })
        .cloned()
        .collect()
}
