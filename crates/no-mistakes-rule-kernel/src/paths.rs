use no_mistakes_invocation::platform::path::{
    os_path_to_slash_cow, strip_normalized_os_path_prefix, strip_os_path_prefix,
};
pub use no_mistakes_ts_facts::path_norm::normalize_path;
use std::borrow::Cow;
use std::path::{Path, PathBuf};

mod symlinks;
pub use symlinks::resolve_path_preserving_symlinks;

#[cfg(test)]
#[path = "paths/tests.rs"]
mod tests;

mod glob;
pub use glob::*;

pub fn normalize_discovery_path(path: &Path) -> PathBuf {
    let normalized = normalize_path(path);
    if normalized.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        normalized
    }
}

pub fn relative_slash_path(root: &Path, path: &Path) -> String {
    relative_slash_path_cow(root, path).into_owned()
}

/// Borrow a UTF-8 repository-relative path when its separators already match the host.
pub fn relative_slash_path_cow<'a>(root: &Path, path: &'a Path) -> Cow<'a, str> {
    if let Some(relative) = strip_os_path_prefix(path, root) {
        return os_path_to_slash_cow(relative);
    }
    Cow::Owned(relative_slash_path_fallback(root, path))
}

/// Borrow a repository-relative path when both inputs are already normalized.
pub(crate) fn relative_normalized_slash_path_cow<'a>(root: &Path, path: &'a Path) -> Cow<'a, str> {
    if let Some(relative) = strip_normalized_os_path_prefix(path, root) {
        return os_path_to_slash_cow(relative);
    }
    Cow::Owned(relative_slash_path_fallback(root, path))
}

fn relative_slash_path_fallback(root: &Path, path: &Path) -> String {
    // `Path::canonicalize` on Windows prefixes `\\?\`, so the check root and a
    // config path can name the same file and still fail `strip_prefix`.
    let root = without_verbatim_prefix(&no_mistakes_invocation::RepoPath::slash_portable_display(
        root,
    ));
    let path = without_verbatim_prefix(&no_mistakes_invocation::RepoPath::slash_portable_display(
        path,
    ));
    if root.is_empty() {
        return path;
    }
    if path == root {
        return String::new();
    }
    let prefix = format!("{root}/");
    path.strip_prefix(&prefix).unwrap_or(&path).to_string()
}

fn without_verbatim_prefix(path: &str) -> String {
    let Some(rest) = path.strip_prefix("//?/") else {
        return path.to_string();
    };
    if let Some(unc) = rest.strip_prefix("UNC/") {
        format!("//{unc}")
    } else {
        rest.to_string()
    }
}

pub fn resolve(root: &Path, path: &Path) -> PathBuf {
    if path.is_absolute() {
        return path.to_path_buf();
    }
    let mut resolved = root.to_path_buf();
    resolved.push(path);
    resolved
}

/// Runner patterns use slash-separated paths. A backslash in a generated
/// directory prefix escapes a literal metacharacter even on Windows.
pub fn runner_glob(pattern: &str) -> Result<globset::Glob, globset::Error> {
    globset::GlobBuilder::new(pattern)
        .backslash_escape(true)
        .build()
}

/// Detect absolute paths from either native or Windows syntax. Finding paths
/// are external input at suppression boundaries, so host-native `Path`
/// parsing alone is not enough to recognize a foreign Windows absolute path.
pub fn is_portably_absolute_path(path: &Path) -> bool {
    let value = no_mistakes_invocation::RepoPath::slash_portable_display(path);
    value.starts_with('/')
        || value.starts_with("//")
        || (value.len() >= 3
            && value.as_bytes()[0].is_ascii_alphabetic()
            && value.as_bytes()[1] == b':'
            && value.as_bytes()[2] == b'/')
}
