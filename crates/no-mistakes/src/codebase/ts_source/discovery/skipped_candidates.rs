/// Folders that hold installed or generated tool state, never imported source.
pub(crate) const NEVER_ADMITTED_DIRS: &[&str] = &["node_modules", ".git", ".next"];

/// The visible source files that discovery leaves out only because of a
/// built-in skipped folder. An import with no other target may admit one.
/// `skip_directories` entries are never candidates.
pub(crate) fn discover_skipped_import_candidates(
    root: &Path,
    skip_directories: &[String],
    visible_paths: &[PathBuf],
) -> Vec<PathBuf> {
    let root = normalize_discovery_path(root);
    let matcher = SkipDirMatcher::from_slice(skip_directories);
    visible_paths
        .iter()
        .take_while(|_| crate::invocation::check_timeout().is_ok())
        // Check extension before normalizing so non-TS/JS files allocate nothing.
        .filter(|path| {
            path.extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| TS_JS_EXTENSIONS.contains(&extension))
        })
        .map(|path| normalized_visible_path(path))
        .filter(|path| {
            path.strip_prefix(&root).is_ok_and(|relative| {
                let mut has_builtin = false;
                for component in relative.components() {
                    if let Some(name) = component.as_os_str().to_str() {
                        if NEVER_ADMITTED_DIRS.contains(&name) {
                            return false;
                        }
                        if SKIP_DIRS.contains(&name) {
                            has_builtin = true;
                        }
                    }
                }
                has_builtin && (skip_directories.is_empty() || !matcher.matches(&root, path, false))
            })
        })
        .collect()
}

/// Remove entries excluded by `filesystem.skipDirectories` from candidates
/// already produced by [`discover_skipped_import_candidates`].
pub(crate) fn filter_skipped_import_candidates(
    root: &Path,
    skip_directories: &[String],
    candidates: Vec<PathBuf>,
) -> Vec<PathBuf> {
    if skip_directories.is_empty() {
        return candidates;
    }
    let root = normalize_discovery_path(root);
    let matcher = SkipDirMatcher::from_slice(skip_directories);
    candidates
        .into_iter()
        .filter(|path| !matcher.matches(&root, path, false))
        .collect()
}
