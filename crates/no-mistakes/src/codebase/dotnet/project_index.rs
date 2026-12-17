use super::DotnetProjectFacts;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

pub(super) fn project_index(
    projects: &BTreeMap<PathBuf, DotnetProjectFacts>,
) -> HashMap<PathBuf, PathBuf> {
    let mut ranked = HashMap::new();
    for project in projects.values() {
        for file in &project.compile_files {
            // Confirmed memberships outrank literal conditional memberships, and
            // both outrank candidates widened from unresolved expressions or
            // malformed imports. Keep every owner in files_by_project for discovery.
            let rank = if project.speculative_files.contains(file) {
                if project.widened_compile_files.contains(file) {
                    0
                } else {
                    1
                }
            } else {
                2
            };
            match ranked.get_mut(file) {
                Some((existing_rank, owner)) => {
                    if rank > *existing_rank || (rank == 2 && *existing_rank == 2) {
                        *existing_rank = rank;
                        *owner = project.project_path.clone();
                    }
                }
                None => {
                    ranked.insert(file.clone(), (rank, project.project_path.clone()));
                }
            }
        }
    }
    ranked
        .into_iter()
        .map(|(file, (_, project))| (file, project))
        .collect()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests {
    use super::*;

    #[test]
    fn literal_uncertain_membership_outranks_widened_candidates() {
        let file = PathBuf::from("/repo/tests/ScenarioTests.cs");
        let parent = PathBuf::from("/repo/Parent.csproj");
        let nested = PathBuf::from("/repo/tests/Checks.csproj");
        let mut projects = BTreeMap::new();
        projects.insert(
            parent.clone(),
            DotnetProjectFacts {
                project_path: parent,
                compile_files: [file.clone()].into_iter().collect(),
                speculative_files: [file.clone()].into_iter().collect(),
                widened_compile_files: [file.clone()].into_iter().collect(),
                ..Default::default()
            },
        );
        projects.insert(
            nested.clone(),
            DotnetProjectFacts {
                project_path: nested.clone(),
                compile_files: [file.clone()].into_iter().collect(),
                speculative_files: [file.clone()].into_iter().collect(),
                ..Default::default()
            },
        );

        assert_eq!(project_index(&projects).get(&file), Some(&nested));
    }
}
