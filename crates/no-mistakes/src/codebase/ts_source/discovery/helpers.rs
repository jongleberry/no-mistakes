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
