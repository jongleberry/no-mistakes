pub fn discover_files_preserving_roots(
    root: &Path,
    extra_skip: &[String],
    preserved_roots: &[PathBuf],
) -> Vec<PathBuf> {
    let visible_files = discover_visible_paths(root);
    discover_files_preserving_roots_from_visible(
        root,
        extra_skip,
        preserved_roots,
        &visible_files,
    )
}

pub fn discover_files_preserving_roots_from_visible(
    root: &Path,
    extra_skip: &[String],
    preserved_roots: &[PathBuf],
    visible_files: &[PathBuf],
) -> Vec<PathBuf> {
    let root = normalize_discovery_path(root);
    let mut preserved_roots: Vec<PathBuf> = preserved_roots
        .iter()
        .map(|path| normalize_discovery_path(path))
        .filter(|path| no_mistakes_invocation::platform::path::os_path_starts_with(path, &root) && path != &root)
        .collect();
    preserved_roots.sort();
    preserved_roots.dedup();

    let matcher = SkipDirMatcher::from_slice(extra_skip);
    if preserved_roots.is_empty() {
        return visible_files
            .iter()
            .map(|path| normalized_visible_path(path))
            .filter(|path| no_mistakes_invocation::platform::path::os_path_starts_with(path, &root))
            .filter(|path| !matcher.matches(&root, path, true))
            .collect();
    }

    let rebased_matchers: Vec<(&std::path::Path, SkipDirMatcher)> = preserved_roots
        .iter()
        .filter_map(|preserved| {
            let rel = preserved.strip_prefix(&root).ok()?;
            let repo_rel = no_mistakes_invocation::RepoPath::from_relative_os_path(rel).ok()?;
            Some((
                preserved.as_path(),
                matcher.rebased_for(&repo_rel),
            ))
        })
        .collect();

    visible_files
        .iter()
        .map(|path| normalized_visible_path(path))
        .filter(|path| no_mistakes_invocation::platform::path::os_path_starts_with(path, &root))
        .filter(|p| {
            !matcher.matches(&root, p, true)
                || rebased_matchers
                    .iter()
                    .any(|(preserved, rebased)| {
                        p.starts_with(preserved) && !rebased.matches(preserved, p, true)
                    })
        })
        .collect()
}
