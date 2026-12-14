//! Thin adapter delegating POSIX relative path helpers to [`no_mistakes_invocation::RepoPath`].

use no_mistakes_invocation::RepoPath;

pub fn normalize(path: &str) -> String {
    RepoPath::normalize_posix_relative(path)
}

pub fn dirname(path: &str) -> String {
    RepoPath::dirname_posix(path)
}
