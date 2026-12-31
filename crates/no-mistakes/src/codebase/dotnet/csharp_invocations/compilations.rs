use crate::codebase::dotnet::{DotnetFactMap, DotnetFileFacts};
use std::path::PathBuf;

impl DotnetFileFacts {
    // Keep the representative fallback for uncertain projects. Only confirmed
    // additional compilations can grant internal access or supply global imports.
    pub(super) fn compilations<'a>(
        &'a self,
        facts: &'a DotnetFactMap,
    ) -> impl Iterator<Item = &'a PathBuf> {
        self.project
            .iter()
            .chain(self.uncertain_resolution_projects.iter().filter(|p| {
                facts.projects.get(*p).is_some_and(|project| {
                    project.compile_files.contains(&self.path)
                        && !project.speculative_files.contains(&self.path)
                })
            }))
    }

    pub(super) fn contexts<'a>(
        &'a self,
        facts: &'a DotnetFactMap,
    ) -> impl Iterator<Item = Compilation<'a>> {
        let mut others = self.compilations(facts).skip(1).peekable();
        let linked = others.peek().is_some();
        std::iter::once(self.project.as_ref())
            .chain(others.map(Some))
            .map(move |project| Compilation {
                file: self,
                project,
                linked,
            })
    }
}

// Only the caller is projected. Declarations can belong to any compilation
// reachable from this one. Never merge two callers' overload sets.
#[derive(Clone, Copy)]
pub(super) struct Compilation<'a> {
    pub file: &'a DotnetFileFacts,
    pub project: Option<&'a PathBuf>,
    pub linked: bool,
}

impl Compilation<'_> {
    pub fn scope(&self, facts: &DotnetFactMap) -> std::collections::BTreeSet<PathBuf> {
        use crate::codebase::dependencies::graph::{dotnet_file_scope, dotnet_project_scope};
        if let Some(project) = self.project.filter(|_| self.linked) {
            dotnet_project_scope(facts, project)
        } else {
            dotnet_file_scope(facts, self.file)
        }
    }

    pub fn owns(&self, facts: &DotnetFactMap, target: &DotnetFileFacts) -> bool {
        self.project
            .is_some_and(|p| target.compilations(facts).any(|other| other == p))
    }
}
