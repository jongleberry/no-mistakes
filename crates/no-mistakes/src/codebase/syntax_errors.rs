//! Syntax errors as people read them: the path from the repository root, once.

use crate::codebase::check_outcome::CheckFailure;
use crate::codebase::ts_source::relative_slash_path;
use no_mistakes_ts_facts::syntax_error::unlocated;
use std::path::Path;

/// Shortens the path in a syntax error. Any other error is returned as it is.
pub fn from_root(root: &Path, error: anyhow::Error) -> anyhow::Error {
    let root = &crate::codebase::ts_resolver::normalize_path(root);
    let text = format!("{error:#}");
    match path_in(&text).filter(|path| Path::new(path).starts_with(root)) {
        Some(path) => {
            let relative = relative_slash_path(root, Path::new(path));
            anyhow::anyhow!(text.replacen(path, &relative, 1))
        }
        None => error,
    }
}

/// Shortens the path in the message, or drops it when `file` already names it and
/// the message starts with the path.
pub fn shorten(root: &Path, failure: &mut CheckFailure) {
    let Some(path) = path_in(&failure.message).filter(|path| Path::new(path).starts_with(root))
    else {
        return;
    };
    let relative = relative_slash_path(root, Path::new(path));
    let named = failure
        .file
        .as_ref()
        .is_some_and(|file| file == Path::new(path) || file == Path::new(&relative));
    failure.message = match unlocated(&failure.message) {
        Some(text) if named && failure.message.starts_with(path) => text.to_owned(),
        _ => failure.message.replacen(path, &relative, 1),
    };
}

/// The path in front of the position of a syntax error.
fn path_in(message: &str) -> Option<&str> {
    let text = unlocated(message)?;
    let before = message[..message.len() - text.len()].trim_end_matches([':', ' ']);
    let path = before.rsplit_once(": ").map_or(before, |(_, path)| path);
    let path = path.trim_start_matches('(');
    (!path.is_empty()).then_some(path)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
