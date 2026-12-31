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

    pub(super) fn shares_compilation(&self, facts: &DotnetFactMap, other: &Self) -> bool {
        self.compilations(facts)
            .any(|project| other.compilations(facts).any(|p| p == project))
    }
}
