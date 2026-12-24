use no_mistakes_invocation::RepoPath;
use std::path::{Component, Path};

/// `arguments`, followed by the root-relative spelling of each one that is an
/// absolute path under `root` or starts with `./` or `../`.
///
/// Reports name files relative to the root, so matching needs that spelling.
/// The given spelling stays: a route such as `/app/orders` is also a path under
/// the root when the project is in `/app`.
pub fn with_root_relative_spellings(root: &Path, arguments: &[String]) -> Vec<String> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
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
    let path =
        crate::codebase::ts_resolver::normalize_path(&RepoPath::resolve_native_path(root, path));
    path.starts_with(root)
        .then(|| crate::codebase::ts_source::relative_slash_path(root, &path))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
