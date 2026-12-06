//! Lexical OS path conversions at I/O boundaries for [`RepoPath`].

use super::{RepoPath, RepoPathError};
use std::path::{Path, PathBuf};

impl RepoPath {
    /// Convert `path` under `root` into a [`RepoPath`] using purely lexical normalization.
    /// Does not follow symlinks or read the filesystem.
    pub fn from_os_path(root: &Path, path: &Path) -> Result<Self, RepoPathError> {
        let root_str = root.to_string_lossy();
        let path_str = path.to_string_lossy();
        let rel = lexical_relative_from_strings(&root_str, &path_str)?;
        Self::parse(&rel)
    }

    /// Parse a host-relative OS path into a [`RepoPath`].
    pub fn from_relative_os_path(path: &Path) -> Result<Self, RepoPathError> {
        Self::parse(&path.to_string_lossy())
    }

    /// Resolve either an absolute path beneath `root` or a `RepoPath`-relative string.
    pub fn from_root_or_relative(root: &Path, raw: &str) -> Result<Self, RepoPathError> {
        if Self::is_portably_absolute(raw) {
            Self::from_os_path(root, Path::new(raw))
        } else {
            Self::parse(raw)
        }
    }

    /// Reconstruct a host OS [`PathBuf`] beneath `root` without `PathBuf::push` prefix resets.
    #[must_use]
    pub fn to_os_path(&self, root: &Path) -> PathBuf {
        if self.is_root() {
            return root.to_path_buf();
        }
        let mut out = root.as_os_str().to_os_string();
        let ends_with_sep = root
            .as_os_str()
            .to_string_lossy()
            .chars()
            .last()
            .is_some_and(std::path::is_separator);
        for (index, segment) in self.0.split('/').enumerate() {
            if !out.is_empty() && (index > 0 || !ends_with_sep) {
                out.push(std::path::MAIN_SEPARATOR_STR);
            }
            out.push(segment);
        }
        PathBuf::from(out)
    }

    /// Resolve `raw` against `root` as an OS [`PathBuf`].
    ///
    /// Uses [`RepoPath`] for in-root paths (normalizing `/` and `\`), returns
    /// native absolute paths outside `root` directly, and joins relative paths
    /// that climb above `root` (`..`) against `root`.
    #[must_use]
    pub fn resolve_os_path(root: &Path, raw: &str) -> PathBuf {
        if let Ok(repo_path) = Self::from_root_or_relative(root, raw) {
            return repo_path.to_os_path(root);
        }
        if Path::new(raw).is_absolute() {
            PathBuf::from(raw)
        } else {
            root.join(raw)
        }
    }

    /// Format `path` relative to `root` with `/` separators when inside `root`,
    /// falling back to a normalized `/` display path when outside `root`.
    #[must_use]
    pub fn relative_os_display(root: &Path, path: &Path) -> String {
        relative_display_from_strings(&root.to_string_lossy(), &path.to_string_lossy())
    }

    /// Render any OS path with `/` separators.
    #[must_use]
    pub fn slash_os_display(path: &Path) -> String {
        path.to_string_lossy().replace('\\', "/")
    }
}

pub(super) fn lexical_relative_from_strings(
    root: &str,
    path: &str,
) -> Result<String, RepoPathError> {
    let norm_root = normalize_slash_os_str(root);
    let norm_path = normalize_slash_os_str(path);
    if norm_root.is_empty() {
        return Ok(norm_path);
    }
    if norm_path == norm_root {
        return Ok(String::new());
    }
    let prefix = if norm_root.ends_with('/') {
        norm_root
    } else {
        format!("{norm_root}/")
    };
    if let Some(stripped) = norm_path.strip_prefix(&prefix) {
        return Ok(stripped.to_string());
    }
    if RepoPath::is_portably_absolute(&norm_path) {
        Err(RepoPathError::Absolute)
    } else {
        Err(RepoPathError::EscapesRoot)
    }
}

pub(super) fn relative_display_from_strings(root: &str, path: &str) -> String {
    let norm_root = normalize_slash_os_str(root);
    let norm_path = normalize_slash_os_str(path);
    if norm_root.is_empty() {
        return norm_path;
    }
    if norm_path == norm_root {
        return String::new();
    }
    let prefix = if norm_root.ends_with('/') {
        norm_root
    } else {
        format!("{norm_root}/")
    };
    norm_path
        .strip_prefix(&prefix)
        .unwrap_or(&norm_path)
        .to_string()
}

pub(super) fn normalize_slash_os_str(raw: &str) -> String {
    let slash = without_verbatim_prefix(&raw.replace('\\', "/"));
    let (prefix, rest) = split_root_prefix(&slash);
    let mut segments: Vec<&str> = Vec::new();
    for segment in rest.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                if prefix.is_empty() {
                    if matches!(segments.last(), Some(&last) if last != "..") {
                        segments.pop();
                    } else {
                        segments.push("..");
                    }
                } else {
                    segments.pop();
                }
            }
            other => segments.push(other),
        }
    }
    if prefix.is_empty() {
        segments.join("/")
    } else if segments.is_empty() {
        prefix.to_string()
    } else {
        format!("{prefix}{}", segments.join("/"))
    }
}

fn split_root_prefix(slash: &str) -> (&str, &str) {
    let bytes = slash.as_bytes();
    if let Some(rest) = slash.strip_prefix("//") {
        // UNC share or double-slash prefix: keep leading `//` as the root anchor.
        ("//", rest)
    } else if let Some(rest) = slash.strip_prefix('/') {
        ("/", rest)
    } else if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && bytes[2] == b'/'
    {
        (&slash[..3], &slash[3..])
    } else {
        ("", slash)
    }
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
