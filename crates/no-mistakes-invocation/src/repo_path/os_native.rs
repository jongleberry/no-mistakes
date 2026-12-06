//! Host-native lexical OS path syntax for [`RepoPath`] conversions.

use super::{RepoPath, RepoPathError};

#[derive(Clone, Copy)]
pub(super) enum OsPathSyntax {
    Posix,
    Windows,
}

impl OsPathSyntax {
    pub(super) fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else {
            Self::Posix
        }
    }

    /// Normalize separators, roots, and dot segments using this host syntax.
    pub(super) fn normalize(self, raw: &str) -> String {
        let slash = match self {
            Self::Posix => raw.to_string(),
            Self::Windows => without_verbatim_prefix(&raw.replace('\\', "/")),
        };
        let (prefix, rest) = split_root_prefix(&slash, matches!(self, Self::Windows));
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
}

/// Parse a host-native relative path. POSIX backslashes and drive-like names
/// are ordinary filename characters; Windows input keeps portable rejection.
pub(super) fn parse_native_relative(
    raw: &str,
    syntax: OsPathSyntax,
) -> Result<RepoPath, RepoPathError> {
    match syntax {
        OsPathSyntax::Windows => RepoPath::parse(raw),
        OsPathSyntax::Posix => fold_posix_native_segments(raw),
    }
}

fn fold_posix_native_segments(raw: &str) -> Result<RepoPath, RepoPathError> {
    if raw.starts_with('/') {
        return Err(RepoPathError::Absolute);
    }
    let mut segments = Vec::new();
    for segment in raw.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                if segments.pop().is_none() {
                    return Err(RepoPathError::EscapesRoot);
                }
            }
            other => segments.push(other),
        }
    }
    Ok(RepoPath(segments.join("/")))
}

fn split_root_prefix(slash: &str, windows: bool) -> (&str, &str) {
    let bytes = slash.as_bytes();
    if let Some(rest) = slash.strip_prefix("//") {
        ("//", rest)
    } else if let Some(rest) = slash.strip_prefix('/') {
        ("/", rest)
    } else if windows
        && bytes.len() >= 3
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
