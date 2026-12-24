use no_mistakes::codebase::ts_source::SkipDirMatcher;
use std::path::{Path, PathBuf};

pub(super) fn filter_filesystem_view(
    root: &Path,
    files: impl Iterator<Item = PathBuf>,
    skip_directories: &[String],
    preserved_roots: &[PathBuf],
    unique_exports_roots: &[PathBuf],
) -> Vec<PathBuf> {
    let matcher = SkipDirMatcher::from_slice(skip_directories);
    let bases: Vec<(&Path, SkipDirMatcher)> = std::iter::once(root)
        .chain(preserved_roots.iter().map(PathBuf::as_path))
        .chain(unique_exports_roots.iter().map(PathBuf::as_path))
        .map(|base| (base, matcher.anchored_at(root, base)))
        .collect();
    files
        .filter(|path| {
            bases
                .iter()
                .any(|(base, skip)| path.starts_with(base) && !skip.matches(base, path, true))
        })
        .collect()
}
