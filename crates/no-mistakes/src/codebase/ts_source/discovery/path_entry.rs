/// Whether a repository-relative `skipDirectories` entry such as `web/gen`
/// leaves `path` out of a rule that reads the shared file view, which only
/// applies name entries.
///
/// A rule that names the folder keeps it: an `include` always decides for
/// itself (it may name the folder through braces or wildcards, which cannot be
/// judged here), and so does a target root at or below the folder.
pub(crate) fn rule_skips_path_entry(
    repo_root: &Path,
    include: &[String],
    targets: &[PathBuf],
    path: &Path,
    skip: &[String],
) -> bool {
    if !include.is_empty() {
        return false;
    }
    let matcher = SkipDirMatcher::from_iter(
        skip.iter()
            .map(String::as_str)
            .filter(|entry| entry.trim_end_matches('/').contains('/')),
    );
    let kept_by_target = targets.iter().any(|target| {
        let relative = target.strip_prefix(repo_root).ok();
        let relative = relative
            .and_then(|rel| no_mistakes_invocation::RepoPath::from_relative_os_path(rel).ok());
        path.starts_with(target)
            && relative.is_some_and(|rel| !matcher.rebased_for(&rel).matches(target, path, false))
    });
    !kept_by_target && matcher.matches(repo_root, path, false)
}
