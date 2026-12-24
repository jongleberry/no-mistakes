use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// The folders one rule's own `include` reopens, looked up from the repository
/// root and from each of the rule's target roots.
pub(crate) fn include_reopened_roots(
    root: &Path,
    skip_directories: &[String],
    includes: &[String],
    target_roots: &[PathBuf],
    files: &[PathBuf],
) -> Vec<PathBuf> {
    let skip = crate::codebase::ts_source::SkipDirMatcher::from_slice(skip_directories);
    let mut reopened = Vec::new();
    for base in std::iter::once(root).chain(target_roots.iter().map(PathBuf::as_path)) {
        for include in includes {
            crate::check_discovery::preserved_roots::push_include_preserved_roots_from_files(
                &mut reopened,
                root,
                base,
                include,
                &skip,
                files,
            );
        }
    }
    reopened
}

/// A file inside the target roots that is not skipped, or that the rule's own
/// `include` reopens. The reopened folders never add a file outside the targets.
pub(crate) fn file_allowed_by_roots_skip_or_include(
    root: &Path,
    skip: &HashSet<&str>,
    path: &Path,
    target_roots: &[PathBuf],
    reopened: &[PathBuf],
) -> bool {
    super::file_allowed_by_roots_and_skip(root, skip, path, target_roots)
        || (target_roots.iter().any(|target| path.starts_with(target))
            && super::file_allowed_by_roots_and_skip(root, skip, path, reopened))
}
