use super::{normalize_path, parse_project, DotnetConfigProject, DotnetProjectFacts};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

#[doc(hidden)]
pub struct ProjectOwner {
    pub path: PathBuf,
    pub imports_mvc: bool,
}

#[doc(hidden)]
pub fn configured_source_files(
    root: &Path,
    all_files: &[PathBuf],
    projects: &[DotnetConfigProject],
    sources: Option<&crate::codebase::ts_source::SourceStore>,
) -> HashMap<PathBuf, ProjectOwner> {
    if projects.is_empty() {
        return HashMap::new();
    }
    let items = crate::codebase::dotnet::linked_items::candidates(all_files, sources);
    let inventory_set = super::project::build_inventory_set(root, all_files);
    let mut parsed = BTreeMap::new();
    for project in projects {
        if let (Some(project), _) = parse_project(root, &items, &inventory_set, project, sources) {
            parsed.insert(project.project_path.clone(), project);
        }
    }
    let by_file = project_index(&parsed);
    let mvc: std::collections::HashSet<_> = parsed
        .values()
        .filter(|project| {
            project
                .usings
                .iter()
                .any(|u| u == "Microsoft.AspNetCore.Mvc")
        })
        .map(|project| &project.project_path)
        .collect();
    all_files
        .iter()
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("cs"))
        .filter_map(|path| {
            let owner = by_file.get(path)?;
            Some((
                normalize_path(path),
                ProjectOwner {
                    path: owner.clone(),
                    imports_mvc: mvc.contains(owner),
                },
            ))
        })
        .collect()
}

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
                i32::from(!project.widened_compile_files.contains(file))
            } else {
                // Prefer production for consumers needing one representative.
                // Resolution below uses all confirmed compilations.
                if project.is_test {
                    2
                } else {
                    3
                }
            };
            match ranked.get_mut(file) {
                Some((existing_rank, owner)) => {
                    if rank > *existing_rank || (rank >= 2 && rank == *existing_rank) {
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

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "project_index_tests.rs"]
mod project_index_tests;
