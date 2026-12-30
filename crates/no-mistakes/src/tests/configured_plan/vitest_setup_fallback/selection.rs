use super::{
    merge_selected, owner_tests, select_with_budget, selected_from_paths, BTreeMap, ConfigProject,
    DiscoveredTests, HashSet, Path, PathBuf, SelectedTest, SetupFallback, TestFramework,
};

/// Select a conservative, project-bounded fallback only after an unsafe setup
/// declaration is relevant to this change. `used` is applied before the global
/// plan limit so ordinary candidates retain their established priority.
#[cfg(any(test, feature = "test-support"))]
pub fn selection(
    root: &Path,
    changed_files: &[PathBuf],
    deleted_files: &[PathBuf],
    projects: Option<&[ConfigProject]>,
    discovered: &DiscoveredTests,
    used: &HashSet<String>,
    limit: usize,
) -> Option<SetupFallback> {
    selection_for_framework(
        TestFramework::Vitest,
        root,
        (changed_files, deleted_files),
        projects,
        discovered,
        used,
        limit,
    )
}

pub fn selection_for_framework(
    framework: TestFramework,
    root: &Path,
    (changed_files, deleted_files): (&[PathBuf], &[PathBuf]),
    projects: Option<&[ConfigProject]>,
    discovered: &DiscoveredTests,
    used: &HashSet<String>,
    limit: usize,
) -> Option<SetupFallback> {
    select_with_budget(
        framework,
        root,
        (changed_files, deleted_files),
        projects,
        discovered,
        used,
        (limit, &HashSet::new()),
    )
}

pub(super) fn mapper_candidates(
    framework: TestFramework,
    root: &Path,
    (changed_files, deleted_files): (&[PathBuf], &[PathBuf]),
    projects: &[ConfigProject],
    discovered: &DiscoveredTests,
    used: &HashSet<String>,
    runner_name: &str,
) -> BTreeMap<String, SelectedTest> {
    let mut candidates = BTreeMap::new();
    for project in projects {
        if framework == TestFramework::Jest
            && matches!(
                project.runtime_aliases,
                no_mistakes_testing_engine::vitest_project_merge::RuntimeAliases::Unknown
            )
        {
            // A mapper can redirect an import from anywhere into this project.
            // Keep these possible consumers out of the canonical import graph.
            let tests = owner_tests(
                root,
                project,
                discovered,
                runner_name,
                crate::integration_tests::types::VitestSetupField::SetupFiles,
            );
            for trigger in changed_files.iter().chain(deleted_files) {
                for candidate in selected_from_paths(
                    root,
                    &tests,
                    "Jest moduleNameMapper fallback",
                    Some(trigger),
                ) {
                    if !used.contains(&candidate.test_file) {
                        candidates
                            .entry(candidate.test_file.clone())
                            .and_modify(|existing| merge_selected(existing, &candidate))
                            .or_insert(candidate);
                    }
                }
            }
        }
    }
    candidates
}
