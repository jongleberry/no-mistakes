use super::{
    select_with_budget, ConfigProject, DiscoveredTests, HashSet, Path, PathBuf, SetupFallback,
    TestFramework,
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
