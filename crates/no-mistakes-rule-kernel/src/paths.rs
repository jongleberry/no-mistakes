use no_mistakes_invocation::platform::path::{os_path_to_slash_cow, strip_os_path_prefix};
pub use no_mistakes_ts_facts::path_norm::normalize_path;
use std::borrow::Cow;
use std::path::{Path, PathBuf};

mod symlinks;
pub use symlinks::resolve_path_preserving_symlinks;

#[cfg(test)]
#[path = "paths/tests.rs"]
mod tests;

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

/// Normalize `./`, duplicate `/`, and literal `..` segments in a glob pattern.
pub fn normalize_glob(pattern: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in pattern.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                let literal_parent = parts.last().is_some_and(|parent| {
                    !parent
                        .chars()
                        .any(|ch| matches!(ch, '*' | '?' | '[' | ']' | '{' | '}' | '\\'))
                });
                if literal_parent {
                    parts.pop();
                } else {
                    parts.push(part);
                }
            }
            _ => parts.push(part),
        }
    }
    parts.join("/")
}

/// `pattern` without its leading `./`. Paths are matched without it, so the check
/// that a configured glob compiles and the matcher that uses it both drop it here.
pub fn without_dot_slash(pattern: &str) -> &str {
    pattern.trim_start_matches("./")
}

/// A glob that matches only `path`. Character classes keep their meaning when a
/// caller turns `\` into `/`; an escaping backslash would not.
pub fn literal_path_glob(path: &str) -> String {
    globset::escape(path).replace('\\', "\\\\")
}

/// `pattern`, relative to `directory`, as a glob relative to the repository. Only
/// `pattern` is glob syntax: a folder such as `app/[slug]` names itself.
pub fn glob_in_directory(directory: &str, pattern: &str) -> String {
    format!("{}/{pattern}", literal_path_glob(directory))
}

/// What follows `directory` in a pattern that repeats it as a path: nothing, or `/…`.
pub fn after_directory<'a>(directory: &str, pattern: &'a str) -> Option<&'a str> {
    pattern
        .strip_prefix(directory)
        .filter(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// A glob built by [`glob_in_directory`] for a message, with the folder unescaped.
/// The longest folder in `directories` that the glob starts with is the one it names.
pub fn authored_glob(directories: &[String], glob: &str) -> String {
    directories
        .iter()
        .filter_map(|directory| {
            let rest = after_directory(&literal_path_glob(directory), glob)?;
            Some((directory, rest))
        })
        .max_by_key(|(directory, _)| directory.len())
        .map_or_else(
            || glob.to_string(),
            |(directory, rest)| format!("{directory}{rest}"),
        )
}

/// Like [`glob_in_directory`], for a pattern that may already repeat `directory`.
pub fn glob_below_directory(directory: &str, pattern: &str) -> String {
    let below = pattern
        .strip_prefix(directory)
        .and_then(|rest| rest.strip_prefix('/'));
    glob_in_directory(directory, below.unwrap_or(pattern))
}

/// The folder that the leading `./` and `../` of `pattern` reach from `directory`,
/// and the glob below it. `None` when they climb past the filesystem root.
pub fn split_glob_directory(directory: &Path, pattern: &str) -> Option<(PathBuf, String)> {
    let mut directory = normalize_path(directory);
    let mut rest = pattern;
    while let Some(below) = rest.strip_prefix("./").unwrap_or(rest).strip_prefix("../") {
        directory = directory.parent()?.to_owned();
        rest = below;
    }
    let rest = rest.strip_prefix("./").unwrap_or(rest).to_owned();
    Some((directory, rest))
}

/// `pattern`, relative to `base`, as a glob relative to `root`.
pub fn rebase_glob(root: &Path, base: &Path, pattern: &str) -> String {
    let pattern = relative_slash_path(Path::new(""), &normalize_path(Path::new(pattern)));
    let Some((directory, rest)) = split_glob_directory(base, &pattern) else {
        return pattern;
    };
    let directory = relative_slash_path(&normalize_path(root), &directory);
    if directory.is_empty() || directory == "." {
        rest
    } else {
        glob_in_directory(&directory, &rest)
    }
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
