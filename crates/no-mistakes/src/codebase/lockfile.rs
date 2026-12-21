pub(crate) use no_mistakes_lockfile::lockfile::pnpm_alias;
pub use no_mistakes_lockfile::lockfile::{
    binary_lockfile_warning, bun, detect_lockfiles_at_refs, detect_manager,
    detect_planning_manager, diff, git_lockfile_path, git_ref_exists, git_show_file,
    is_binary_lockfile, npm, packages_for_diff, packages_for_optional_diff, parse_importers,
    parse_lockfile, pnpm, policy, read_worktree_lockfile, validate, yarn, LockfileDiff,
    PackageManager, PnpmImporter, PnpmImporterDependency, ResolutionKind, ResolvedPackage,
    LOCKFILE_BASENAMES,
};

pub fn detect_worktree_lockfiles(
    git_root: &std::path::Path,
    root: &std::path::Path,
    base: &str,
    visible_paths: &[std::path::PathBuf],
) -> std::io::Result<Vec<std::path::PathBuf>> {
    use super::ts_resolver::normalize_path;

    no_mistakes_lockfile::lockfile::detect_worktree_lockfiles(git_root, root, base, |candidate| {
        let candidate = normalize_path(candidate);
        visible_paths
            .iter()
            .any(|path| normalize_path(path) == candidate)
    })
}
