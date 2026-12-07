//! Lexical OS path conversions at I/O boundaries for [`RepoPath`].

use super::os_native::{parse_native_relative, OsPathSyntax};
use super::{RepoPath, RepoPathError};
use std::path::{Path, PathBuf};

impl RepoPath {
    /// Convert `path` under `root` into a [`RepoPath`] using purely lexical normalization.
    /// Does not follow symlinks or read the filesystem.
    pub fn from_os_path(root: &Path, path: &Path) -> Result<Self, RepoPathError> {
        let syntax = OsPathSyntax::current();
        let root_str = root.to_string_lossy();
        let path_str = path.to_string_lossy();
        let rel = lexical_relative_from_strings(&root_str, &path_str, syntax)?;
        parse_native_relative(&rel, syntax)
    }

    /// Parse a host-relative OS path into a [`RepoPath`].
    pub fn from_relative_os_path(path: &Path) -> Result<Self, RepoPathError> {
        parse_native_relative(&path.to_string_lossy(), OsPathSyntax::current())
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
            let normalized = raw.replace('\\', "/");
            if Path::new(&normalized).is_absolute() {
                root.join(raw)
            } else {
                root.join(normalized)
            }
        }
    }

    /// Resolve a host-native [`Path`] against `root` without rewriting host
    /// separators or normalizing `..` segments.
    ///
    /// Returns `path` directly when it is already absolute on the host OS;
    /// otherwise joins it onto `root` via [`Path::join`].
    #[must_use]
    pub fn resolve_native_path(root: &Path, path: &Path) -> PathBuf {
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            root.join(path)
        }
    }

    /// Format `path` relative to `root` with `/` separators when inside `root`,
    /// falling back to a normalized `/` display path when outside `root`.
    #[must_use]
    pub fn relative_os_display(root: &Path, path: &Path) -> String {
        relative_display_from_strings(
            &root.to_string_lossy(),
            &path.to_string_lossy(),
            OsPathSyntax::current(),
        )
    }

    /// Render any OS path with host separators normalized for display.
    #[must_use]
    pub fn slash_os_display(path: &Path) -> String {
        let display = path.to_string_lossy();
        if cfg!(windows) {
            display.replace('\\', "/")
        } else {
            display.into_owned()
        }
    }

    /// Borrow a UTF-8 path with no `\` separators, or allocate with `\` replaced by `/`.
    #[must_use]
    pub fn slash_portable_cow(path: &Path) -> std::borrow::Cow<'_, str> {
        match path.to_string_lossy() {
            std::borrow::Cow::Borrowed(text) if !text.contains('\\') => {
                std::borrow::Cow::Borrowed(text)
            }
            text => std::borrow::Cow::Owned(text.replace('\\', "/")),
        }
    }

    /// Render a portable-syntax path with `/` separators on every host.
    #[must_use]
    pub fn slash_portable_display(path: &Path) -> String {
        Self::slash_portable_cow(path).into_owned()
    }

    /// Replace `placeholder` in `template` with `dir`'s native OS path string,
    /// preserving host separators and Windows verbatim prefixes (`\\?\`).
    #[must_use]
    pub fn expand_native_dir_placeholder(template: &str, placeholder: &str, dir: &Path) -> String {
        if !template.contains(placeholder) {
            return template.to_string();
        }
        template.replace(placeholder, &dir.to_string_lossy())
    }
}

pub(super) fn lexical_relative_from_strings(
    root: &str,
    path: &str,
    syntax: OsPathSyntax,
) -> Result<String, RepoPathError> {
    let (norm_path, stripped) = strip_root(root, path, syntax);
    if let Some(stripped) = stripped {
        return Ok(stripped);
    }
    if RepoPath::is_portably_absolute(&norm_path) {
        Err(RepoPathError::Absolute)
    } else {
        Err(RepoPathError::EscapesRoot)
    }
}

pub(super) fn relative_display_from_strings(
    root: &str,
    path: &str,
    syntax: OsPathSyntax,
) -> String {
    let (norm_path, stripped) = strip_root(root, path, syntax);
    stripped.unwrap_or(norm_path)
}

fn strip_root(root: &str, path: &str, syntax: OsPathSyntax) -> (String, Option<String>) {
    let norm_root = syntax.normalize(root);
    let norm_path = syntax.normalize(path);
    if norm_root.is_empty() {
        let stripped = norm_path.clone();
        return (norm_path, Some(stripped));
    }
    if norm_path == norm_root {
        return (norm_path, Some(String::new()));
    }
    let prefix = if norm_root.ends_with('/') {
        norm_root
    } else {
        format!("{norm_root}/")
    };
    let stripped = norm_path.strip_prefix(&prefix).map(str::to_string);
    (norm_path, stripped)
}
