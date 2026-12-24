use std::path::{Path, PathBuf};

use no_mistakes::codebase::ts_source::{rebased_for_anchor, SkipDirMatcher};

pub(super) fn filter_filesystem_view(
    root: &Path,
    files: impl Iterator<Item = PathBuf>,
    skip_directories: &[String],
    preserved_roots: &[PathBuf],
    unique_exports_roots: &[PathBuf],
) -> Vec<PathBuf> {
    let matcher = SkipDirMatcher::from_slice(skip_directories);
    let preserved: Vec<(&PathBuf, SkipDirMatcher)> = preserved_roots
        .iter()
        .map(|anchor| (anchor, rebased_for_anchor(root, anchor, &matcher)))
        .collect();
    let unique_exports: Vec<(&PathBuf, SkipDirMatcher)> = unique_exports_roots
        .iter()
        .map(|anchor| (anchor, rebased_for_anchor(root, anchor, &matcher)))
        .collect();
    files
        .filter(|path| {
            (path.starts_with(root) && !matcher.matches(root, path, true))
                || preserved.iter().any(|(anchor, anchor_matcher)| {
                    path.starts_with(anchor) && !anchor_matcher.matches(anchor, path, true)
                })
                || unique_exports.iter().any(|(anchor, anchor_matcher)| {
                    path.starts_with(anchor) && !anchor_matcher.matches(anchor, path, true)
                })
        })
        .collect()
}
