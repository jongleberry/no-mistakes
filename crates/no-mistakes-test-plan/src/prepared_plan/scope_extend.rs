pub(super) struct SeedScopeRequest<'a> {
    pub(super) root: &'a Path,
    pub(super) args: &'a PlanArgs,
    pub(super) config: &'a NoMistakesConfig,
    pub(super) config_path: Option<&'a Path>,
    pub(super) tsconfig: &'a TsConfig,
    pub(super) visible_paths: &'a VisiblePathSnapshot,
    pub(super) root_visible_paths: &'a [PathBuf],
    pub(super) sources: &'a SourceStore,
    pub(super) discovery_files: &'a [PathBuf],
    pub(super) skipped_files: usize,
    pub(super) prepared_graph_config: &'a PreparedGraphConfig,
    pub(super) prepared_test_projects: &'a PreparedTestProjects,
    pub(super) collected: &'a ChangedFiles,
}

pub(super) fn extend_unique(
    seen: &mut PathSet,
    target: &mut Vec<PathBuf>,
    paths: impl IntoIterator<Item = PathBuf>,
) -> usize {
    let mut added = 0usize;
    for path in paths {
        if seen.insert(path.clone()) {
            target.push(path);
            added += 1;
        }
    }
    added
}

#[cfg(test)]
#[path = "scope/tests.rs"]
mod tests;
