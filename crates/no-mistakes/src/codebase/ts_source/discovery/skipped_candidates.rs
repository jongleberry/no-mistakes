/// Folders that hold installed or generated tool state, never imported source.
const NEVER_ADMITTED_DIRS: &[&str] = &["node_modules", ".git", ".next"];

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
        .map(|path| normalized_visible_path(path))
        // The cheap test first: the matcher calls below see only source files.
        .filter(|path| {
            path.extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| TS_JS_EXTENSIONS.contains(&extension))
        })
        .filter(|path| {
            path.strip_prefix(&root).is_ok_and(|relative| {
                let mut names = relative.components().filter_map(|part| part.as_os_str().to_str());
                matcher.matches(&root, path, true)
                    && !matcher.matches(&root, path, false)
                    && !names.any(|name| NEVER_ADMITTED_DIRS.contains(&name))
            })
        })
        .collect()
}
