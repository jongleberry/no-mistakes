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

struct DotnetEdgeVisibility<'a> {
    file_scopes: FxHashMap<&'a Path, usize>,
    visible_by_scope: Vec<Vec<&'a Path>>,
}

impl<'a> DotnetEdgeVisibility<'a> {
    fn new(facts: &'a crate::codebase::dotnet::DotnetFactMap) -> Self {
        let project_scopes: FxHashMap<&Path, std::collections::BTreeSet<PathBuf>> = facts
            .projects
            .keys()
            .map(|project| {
                (
                    project.as_path(),
                    dotnet_project_scope(facts, project.as_path()),
                )
            })
            .collect();
        let visible_by_project: FxHashMap<&Path, Vec<&Path>> = facts
            .projects
            .iter()
            .map(|(path, project)| {
                let mut visible: Vec<&Path> = project
                    .uncertain_removed_files
                    .iter()
                    .map(PathBuf::as_path)
                    .chain(
                        project
                            .compile_files
                            .iter()
                            .filter(|target| {
                                !project.speculative_files.contains(*target)
                                    || project.without_framework
                                    || facts
                                        .files
                                        .get(*target)
                                        .and_then(|file| file.project.as_ref())
                                        == Some(path)
                            })
                            .map(PathBuf::as_path),
                    )
                    .collect();
                visible.sort_unstable();
                visible.dedup();
                (path.as_path(), visible)
            })
            .collect();
        let mut scope_ids: FxHashMap<std::collections::BTreeSet<PathBuf>, usize> = fx_map();
        let mut visible_by_scope = Vec::new();
        let mut file_scopes = FxHashMap::default();
        for file in facts.files.values() {
            let mut allowed = std::collections::BTreeSet::new();
            if let Some(project) = &file.project {
                allowed.extend(
                    project_scopes
                        .get(project.as_path())
                        .cloned()
                        .unwrap_or_else(|| dotnet_project_scope(facts, project)),
                );
            }
            for project in &file.uncertain_resolution_projects {
                if Some(project) != file.project.as_ref() {
                    allowed.extend(
                        project_scopes
                            .get(project.as_path())
                            .cloned()
                            .unwrap_or_else(|| dotnet_project_scope(facts, project)),
                    );
                }
            }
            let scope = if let Some(scope) = scope_ids.get(&allowed) {
                *scope
            } else {
                let mut visible: Vec<&Path> = allowed
                    .iter()
                    .flat_map(|project| {
                        visible_by_project
                            .get(project.as_path())
                            .into_iter()
                            .flatten()
                    })
                    .copied()
                    .collect();
                visible.sort_unstable();
                visible.dedup();
                let scope = visible_by_scope.len();
                visible_by_scope.push(visible);
                scope_ids.insert(allowed.clone(), scope);
                scope
            };
            file_scopes.insert(file.path.as_path(), scope);
        }
        Self {
            file_scopes,
            visible_by_scope,
        }
    }

    fn scope(&self, file: &crate::codebase::dotnet::DotnetFileFacts) -> usize {
        self.file_scopes[file.path.as_path()]
    }

    fn scoped_targets<'t>(
        &self,
        scope: usize,
        targets: &'t std::collections::BTreeSet<PathBuf>,
    ) -> Vec<&'t PathBuf> {
        #[cfg(any(test, feature = "test-instrumentation"))]
        DOTNET_TARGET_SELECTIONS.with(|count| count.set(count.get() + 1));
        let visible = &self.visible_by_scope[scope];
        targets
            .iter()
            .filter(|target| {
                visible
                    .binary_search_by(|probe| (*probe).cmp(target.as_path()))
                    .is_ok()
            })
            .collect()
    }
}

#[cfg(any(test, feature = "test-instrumentation"))]
thread_local! {
    static DOTNET_TARGET_SELECTIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(any(test, feature = "test-instrumentation"))]
fn reset_dotnet_target_selections() {
    DOTNET_TARGET_SELECTIONS.with(|count| count.set(0));
}

#[cfg(any(test, feature = "test-instrumentation"))]
fn dotnet_target_selections() -> usize {
    DOTNET_TARGET_SELECTIONS.with(|count| count.get())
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
