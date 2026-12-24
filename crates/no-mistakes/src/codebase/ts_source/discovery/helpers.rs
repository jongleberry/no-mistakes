/// Skip evaluation anchored at a preserved root inside the repository.
/// Repo-relative multi-segment entries keep their repository anchor: entries
/// blocking the preserved root itself are rescinded, entries beneath it are
/// re-anchored, and unrelated entries never match inside it.
pub(crate) fn is_under_skipped_dir_within_preserved(
    repo_root: &Path,
    preserved_root: &Path,
    path: &Path,
    extra_skip: &HashSet<&str>,
) -> bool {
    let matcher = SkipDirMatcher::from_iter(extra_skip.iter().copied());
    if preserved_root == repo_root {
        return matcher.matches(preserved_root, path, true);
    }
    let Ok(rel) = preserved_root.strip_prefix(repo_root) else {
        return matcher.matches(preserved_root, path, true);
    };
    let Ok(repo_rel) = no_mistakes_invocation::RepoPath::from_relative_os_path(rel) else {
        return matcher.matches(preserved_root, path, true);
    };
    matcher
        .rebased_for(&repo_rel)
        .matches(preserved_root, path, true)
}

pub(crate) fn is_under_skipped_dir(root: &Path, path: &Path, extra_skip: &HashSet<&str>) -> bool {
    let Ok(rel) = path.strip_prefix(root) else {
        return false;
    };
    if rel.components().any(|component| {
        component
            .as_os_str()
            .to_str()
            .is_some_and(|name| SKIP_DIRS.contains(&name) || extra_skip.contains(name))
    }) {
        return true;
    }
    let Ok(repo_rel) = no_mistakes_invocation::RepoPath::from_relative_os_path(rel) else {
        return false;
    };
    extra_skip.iter().any(|entry| {
        no_mistakes_invocation::RepoPath::parse(entry)
            .is_ok_and(|prefix| !prefix.is_root() && prefix.contains(&repo_rel))
    })
}

pub fn is_under_configured_skip_directories(
    root: &Path,
    path: &Path,
    extra_skip: &[String],
) -> bool {
    if extra_skip.is_empty() {
        return false;
    }
    let root = normalize_discovery_path(root);
    let path = normalize_discovery_path(path);
    SkipDirMatcher::from_slice(extra_skip).matches(&root, &path, false)
}

pub(crate) fn filter_paths_by_configured_skip_directories(
    root: &Path,
    extra_skip: &[String],
    paths: &[PathBuf],
) -> Vec<PathBuf> {
    if extra_skip.is_empty() {
        return paths.to_vec();
    }
    let root = normalize_discovery_path(root);
    let matcher = SkipDirMatcher::from_slice(extra_skip);
    paths
        .iter()
        .filter(|path| !matcher.matches(&root, path, false))
        .cloned()
        .collect()
}

pub fn discover_with_extensions(
    root: &Path,
    extra_skip: &[String],
    extensions: &[&str],
) -> Vec<PathBuf> {
    discover_files(root, extra_skip)
        .into_iter()
        .filter(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| extensions.contains(&ext))
        })
        .collect()
}

pub fn discover_with_basenames(
    root: &Path,
    extra_skip: &[String],
    basenames: &[&str],
) -> Vec<PathBuf> {
    discover_files(root, extra_skip)
        .into_iter()
        .filter(|path| {
            path.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| basenames.contains(&n))
        })
        .collect()
}

pub use no_mistakes_ts_analysis::text::line_number;
