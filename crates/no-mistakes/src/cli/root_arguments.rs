use crate::codebase::dependencies::parse_entrypoint;
use crate::codebase::missing_paths::{not_a_file, unknown_paths};
use crate::codebase::ts_resolver::normalize_path;
use anyhow::Result;
use no_mistakes_invocation::RepoPath;
use std::path::{Component, Path, PathBuf};

/// Validates file arguments against disk and Git before returning their
/// root-relative spellings.
pub fn checked_root_relative_spellings(root: &Path, arguments: &[String]) -> Result<Vec<String>> {
    checked_spellings(root, arguments, RootKind::File, |_| false)
}

pub(crate) enum RootKind {
    File,
    Queue,
    Server,
}

/// Like [`checked_root_relative_spellings`], accepting known graph nodes and
/// optionally `file#job` fragments or `/`-prefixed route filters.
pub(crate) fn checked_spellings(
    root: &Path,
    arguments: &[String],
    kind: RootKind,
    is_known: impl Fn(&str) -> bool,
) -> Result<Vec<String>> {
    if arguments.is_empty() {
        return Ok(Vec::new());
    }
    let root = normalize_path(root);
    let mut spellings = arguments.to_vec();
    let mut pending = Vec::new();
    for argument in arguments {
        let relative = root_relative_spelling(&root, argument);
        let known = is_known(argument) || relative.as_deref().is_some_and(&is_known);
        spellings.extend(relative);
        if known {
            continue;
        }
        let raw = if matches!(kind, RootKind::Queue) {
            parse_entrypoint(argument).0
        } else {
            PathBuf::from(argument)
        };
        let resolved = normalize_path(&crate::config::resolve(&root, &raw));
        if matches!(kind, RootKind::Server)
            && argument.starts_with('/')
            // A filtered route can share the project prefix, e.g. /app/orders.
            && (!resolved.starts_with(&root) || raw.extension().is_none())
        {
            continue;
        }
        pending.push((raw, resolved));
    }
    if !pending.is_empty() {
        let unknown = unknown_paths(&root, pending.iter().map(|(_, path)| path.clone()), None)?;
        if let Some((raw, _)) = pending.iter().find(|(_, path)| unknown.contains(path)) {
            return Err(not_a_file(raw));
        }
    }
    Ok(spellings)
}

/// `arguments`, followed by the root-relative spelling of each one that is an
/// absolute path under `root` or starts with `./` or `../`.
///
/// Reports name files relative to the root, so matching needs that spelling.
/// The given spelling stays: a route such as `/app/orders` is also a path under
/// the root when the project is in `/app`.
pub fn with_root_relative_spellings(root: &Path, arguments: &[String]) -> Vec<String> {
    let root = normalize_path(root);
    let relative = arguments
        .iter()
        .filter_map(|argument| root_relative_spelling(&root, argument));
    arguments.iter().cloned().chain(relative).collect()
}

fn root_relative_spelling(root: &Path, argument: &str) -> Option<String> {
    let path = Path::new(argument);
    let first = path.components().next()?;
    if !path.is_absolute() && !matches!(first, Component::CurDir | Component::ParentDir) {
        return None;
    }
    let path = normalize_path(&RepoPath::resolve_native_path(root, path));
    path.starts_with(root)
        .then(|| crate::codebase::ts_source::relative_slash_path(root, &path))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
