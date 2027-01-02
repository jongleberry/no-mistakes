pub use no_mistakes_lockfile::lockfile::pnpm_alias;
pub use no_mistakes_lockfile::lockfile::{
    binary_lockfile_warning, bun, detect_lockfiles_at_refs, detect_manager,
    detect_planning_manager, diff, git_lockfile_path, git_ref_exists, git_show_file,
    is_binary_lockfile, npm, packages_for_diff, packages_for_optional_diff, parse_importers,
    parse_lockfile, pnpm, policy, read_worktree_lockfile, validate, yarn, LockfileDiff,
    PackageManager, PnpmImporter, PnpmImporterDependency, ResolutionKind, ResolvedPackage,
    LOCKFILE_BASENAMES,
};

/// A missing file can represent an addition or deletion only in a valid tree.
pub fn validate_diff_revision(
    git_root: &std::path::Path,
    side: &str,
    revision: &str,
) -> anyhow::Result<()> {
    if !git_ref_exists(git_root, &format!("{revision}^{{tree}}"))? {
        anyhow::bail!("{side} ref `{revision}` does not exist or does not resolve to a tree");
    }
    Ok(())
}

/// Validate before auto-discovery, which can legitimately return no files.
/// An explicit path may exist on only one side of the comparison.
pub fn validate_diff_inputs(
    git_root: &std::path::Path,
    root: &std::path::Path,
    base: &str,
    head: Option<&str>,
    lockfile: Option<&std::path::Path>,
) -> anyhow::Result<()> {
    use super::missing_paths::{
        classify_missing_paths, not_a_file, unknown_paths, DELETED_EARLIER_FILE,
    };
    no_mistakes_rule_kernel::git_partial_clone::warn_if_partial_clone(git_root)?;
    validate_diff_revision(git_root, "base", base)?;
    if let Some(head) = head {
        validate_diff_revision(git_root, "head", head)?;
    }
    let Some(raw) = lockfile else { return Ok(()) };
    let path = super::ts_resolver::normalize_path(&crate::config::resolve(root, raw));
    let missing = classify_missing_paths(git_root, [path.clone()], Some(base))?;
    let unresolved = missing.unknown.contains(&path)
        || missing
            .warned
            .get(&path)
            .is_some_and(|reason| *reason != DELETED_EARLIER_FILE);
    if unresolved && (head.is_none() || !unknown_paths(git_root, [path], head)?.is_empty()) {
        return Err(not_a_file(raw));
    }
    Ok(())
}

pub fn detect_worktree_lockfiles(
    git_root: &std::path::Path,
    root: &std::path::Path,
    base: &str,
    visible_paths: &[std::path::PathBuf],
) -> std::io::Result<Vec<std::path::PathBuf>> {
    use super::ts_resolver::{normalize_path, visible_candidates};

    let lockfiles = LOCKFILE_BASENAMES.iter().map(|name| {
        normalize_path(&no_mistakes_invocation::RepoPath::resolve_os_path(
            root, name,
        ))
    });
    let visible = visible_candidates(lockfiles, visible_paths);
    no_mistakes_lockfile::lockfile::detect_worktree_lockfiles(git_root, root, base, |candidate| {
        visible.contains(&normalize_path(candidate))
    })
}

#[cfg(all(test, feature = "test-instrumentation"))]
#[path = "lockfile_tests.rs"]
mod tests;
