//! OS-neutral repository-relative path type and pure lexical operations.

pub mod cli_target;
mod os;
mod os_native;
mod traits;

/// Error returned when parsing or joining an invalid [`RepoPath`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepoPathError {
    /// Path started with a POSIX root, UNC prefix, or drive-qualified prefix.
    Absolute,
    /// Relative `..` traversal escaped above the repository root.
    EscapesRoot,
}

/// Canonical `/`‑separated path relative to a repository root (`""` represents root).
///
/// Equality, ordering, and hashing are case-preserving and case-sensitive across hosts;
/// OS path conversions are purely lexical and preserve symlink identities.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RepoPath(String);

impl RepoPath {
    /// Repository root path (`""`, displayed as `"."` via [`Self::display_or_dot`]).
    #[must_use]
    pub fn root() -> Self {
        Self(String::new())
    }

    /// Parse and lexically normalize a repository-relative string (`/` or `\` separated).
    pub fn parse(raw: &str) -> Result<Self, RepoPathError> {
        fold_relative_segments(Vec::new(), raw)
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    #[must_use]
    pub fn into_string(self) -> String {
        self.0
    }

    #[must_use]
    pub fn is_root(&self) -> bool {
        self.0.is_empty()
    }

    #[must_use]
    pub fn display_or_dot(&self) -> &str {
        if self.0.is_empty() {
            "."
        } else {
            &self.0
        }
    }

    #[must_use]
    pub fn parent(&self) -> Option<Self> {
        if self.0.is_empty() {
            return None;
        }
        Some(match self.0.rfind('/') {
            Some(index) => Self(self.0[..index].to_string()),
            None => Self::root(),
        })
    }

    #[must_use]
    pub fn file_name(&self) -> Option<&str> {
        if self.0.is_empty() {
            return None;
        }
        Some(self.0.rsplit_once('/').map_or(self.0.as_str(), |(_, n)| n))
    }

    #[must_use]
    pub fn extension(&self) -> Option<&str> {
        let name = self.file_name()?;
        let (stem, ext) = name.rsplit_once('.')?;
        (!stem.is_empty()).then_some(ext)
    }

    /// Join a relative string onto `self`, collapsing `.` and internal `..`.
    pub fn join(&self, rel: &str) -> Result<Self, RepoPathError> {
        let base = if self.is_root() {
            Vec::new()
        } else {
            self.0.split('/').collect()
        };
        fold_relative_segments(base, rel)
    }

    /// True when `other` equals `self` or lies strictly beneath `self`.
    #[must_use]
    pub fn contains(&self, other: &Self) -> bool {
        self.is_root()
            || other.0 == self.0
            || other
                .0
                .strip_prefix(&self.0)
                .is_some_and(|rest| rest.starts_with('/'))
    }

    /// True when `self` equals normalized `dir` or lies beneath `dir/`.
    #[must_use]
    pub fn starts_with_dir(&self, dir: &str) -> bool {
        let Ok(prefix) = Self::parse(dir) else {
            return false;
        };
        prefix.contains(self)
    }

    #[must_use]
    pub fn has_segment(&self, segment: &str) -> bool {
        !self.is_root() && self.0.split('/').any(|part| part == segment)
    }

    #[must_use]
    pub fn eq_ignore_ascii_case(&self, other: &Self) -> bool {
        self.0.eq_ignore_ascii_case(&other.0)
    }

    /// Detect absolute paths from either POSIX or Windows syntax on any host.
    #[must_use]
    pub fn is_portably_absolute(raw: &str) -> bool {
        let bytes = raw.as_bytes();
        raw.starts_with('/')
            || raw.starts_with('\\')
            || (bytes.len() >= 3
                && bytes[0].is_ascii_alphabetic()
                && bytes[1] == b':'
                && matches!(bytes[2], b'/' | b'\\'))
    }

    /// Collapse `.` and internal `..` while preserving leading `..`, `/` separators, and escapes.
    #[must_use]
    pub fn normalize_posix_relative(raw: &str) -> String {
        let mut segments: Vec<&str> = Vec::new();
        for segment in raw.split('/') {
            match segment {
                "" | "." => {}
                ".." => match segments.last() {
                    Some(&last) if last != ".." => {
                        segments.pop();
                    }
                    _ => segments.push(".."),
                },
                other => segments.push(other),
            }
        }
        if segments.is_empty() {
            ".".to_string()
        } else {
            segments.join("/")
        }
    }

    /// Parent directory of `path`, or `"."` when `path` has no `/`.
    #[must_use]
    pub fn dirname_posix(raw: &str) -> String {
        match raw.rfind('/') {
            Some(0) => "/".to_string(),
            Some(index) => raw[..index].to_string(),
            None => ".".to_string(),
        }
    }
}

fn fold_relative_segments<'a>(
    mut segments: Vec<&'a str>,
    raw: &'a str,
) -> Result<RepoPath, RepoPathError> {
    if RepoPath::is_portably_absolute(raw) {
        return Err(RepoPathError::Absolute);
    }
    for segment in raw.split(['/', '\\']) {
        match segment {
            "" | "." => {}
            ".." => {
                if segments.pop().is_none() {
                    return Err(RepoPathError::EscapesRoot);
                }
            }
            other => {
                if segments.is_empty()
                    && matches!(other.as_bytes(), [drive, b':', ..] if drive.is_ascii_alphabetic())
                {
                    return Err(RepoPathError::Absolute);
                }
                segments.push(other);
            }
        }
    }
    Ok(RepoPath(segments.join("/")))
}

#[cfg(test)]
mod tests;
