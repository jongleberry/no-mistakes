use crate::codebase::ts_resolver::normalize_path;
use no_mistakes_invocation::RepoPath;
use std::path::Path;

/// A repository folder or file named by configuration, with `./src` and `src/`
/// both meaning `src`.
pub(super) fn build_path(parts: &[&str]) -> String {
    let joined = parts
        .iter()
        .filter(|&&part| !part.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join("/");
    RepoPath::slash_portable_display(&normalize_path(Path::new(&joined)))
}

/// Preserve the directory/wildcard spelling, allowing an extension on files.
/// Exact aliases may also name the directory's index file.
pub(super) fn target_matches(expected: &str, target: &str) -> bool {
    if target == expected {
        return true;
    }
    let Some(suffix) = target.strip_prefix(expected) else {
        return false;
    };
    let extension = suffix.strip_prefix('.').or_else(|| {
        (!expected.contains('*'))
            .then(|| suffix.strip_prefix("/index."))
            .flatten()
    });
    extension
        .is_some_and(|extension| !extension.is_empty() && !extension.contains(['/', '\\', '*']))
        && (!expected.contains('*') || expected.ends_with('*'))
}

/// The bare prefix names an entry into its folder: the folder by the rules of
/// `target_matches`, or any file below it.
pub(super) fn bare_target_matches(folder: &str, target: &str) -> bool {
    if target_matches(folder, target) {
        return true;
    }
    let below = folder.is_empty()
        || target
            .strip_prefix(folder)
            .is_some_and(|rest| rest.starts_with('/'));
    below && !target.contains('*')
}

/// `target` is the repository path of a `paths` target.
pub(super) fn target_exists(root: &Path, expected: &str, target: &str) -> bool {
    if let Some((directory, _)) = target.split_once('*') {
        return crate::config::resolve(root, Path::new(directory.trim_end_matches('/'))).is_dir();
    }
    let path = crate::config::resolve(root, Path::new(target));
    // A bare directory may itself contain a dot; only an added file suffix
    // changes the mapping from the existing directory form to a file form.
    if target == expected {
        path.is_dir()
    } else {
        path.is_file()
    }
}
