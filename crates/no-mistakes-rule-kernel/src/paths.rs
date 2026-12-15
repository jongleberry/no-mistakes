use no_mistakes_invocation::platform::path::os_path_to_slash_string;
pub use no_mistakes_ts_facts::path_norm::normalize_path;
use std::path::{Path, PathBuf};

pub fn normalize_discovery_path(path: &Path) -> PathBuf {
    let normalized = normalize_path(path);
    if normalized.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        normalized
    }
}

pub fn relative_slash_path(root: &Path, path: &Path) -> String {
    if let Ok(relative) = path.strip_prefix(root) {
        return os_path_to_slash_string(relative);
    }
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
