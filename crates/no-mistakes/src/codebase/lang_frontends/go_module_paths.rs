//! The import path of a Go file's package.
use super::super::facts::LangFactMap;
use crate::codebase::ts_source::SourceStore;
use std::collections::{BTreeSet, HashMap};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// The module that the `go.mod` in `folder` names: `None` without that file,
/// and `Some(None)` when it cannot be read or names no module.
fn read_go_module(folder: &Path, sources: &SourceStore) -> Option<Option<String>> {
    let manifest = crate::config::resolve(folder, Path::new("go.mod"));
    match sources.read_path(&manifest) {
        Ok(source) => Some(source.lines().find_map(|line| {
            line.strip_prefix("module ")
                .map(|value| value.split("//").next().unwrap_or(value).trim())
                .map(|value| value.trim_matches('"').to_string())
        })),
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(_) => Some(None),
    }
}

/// The import path of a listed folder: the module line of the nearest `go.mod`
/// at or above it, within `repository`, and the folder below that file. Unknown
/// when that file gives no module: one further up does not name the folder.
pub(super) fn folder_import_path(
    folder: &Path,
    repository: &Path,
    sources: &SourceStore,
) -> Option<String> {
    let (above, module) = folder
        .ancestors()
        .take_while(|above| above.starts_with(repository))
        .find_map(|above| Some((above, read_go_module(above, sources)?)))?;
    let module = module?;
    let below = folder.strip_prefix(above).ok()?;
    let below = no_mistakes_invocation::RepoPath::slash_os_display(below);
    Some(match below.as_str() {
        "" => module,
        below => format!("{module}/{below}"),
    })
}

/// A file below `vendor/` is imported by the path after it.
pub(super) fn vendored_import_path(path: &Path, repository: &Path) -> Option<String> {
    let folder = path.parent()?.strip_prefix(repository).ok()?;
    let folder = no_mistakes_invocation::RepoPath::slash_os_display(folder);
    let folder = format!("/{folder}");
    let (_, imported) = folder.rsplit_once("/vendor/")?;
    Some(imported.to_string())
}

/// The modules that no `go.mod` names, so only their folder is known.
pub(super) fn folder_only_modules(
    facts: &LangFactMap,
    roots: &[PathBuf],
    manifests: &HashMap<PathBuf, Option<String>>,
    repository: &Path,
) -> BTreeSet<String> {
    let files = facts.files.values();
    files
        .filter(|file| vendored_import_path(&file.path, repository).is_none())
        .filter(|file| {
            let owner = roots
                .iter()
                .filter(|root| file.path.starts_with(root))
                .max_by_key(|root| root.components().count());
            owner.is_some_and(|root| manifests.get(root).is_some_and(Option::is_none))
        })
        .filter_map(|file| file.module.clone())
        .collect()
}

pub(super) fn go_import_path(
    path: &Path,
    roots: &[PathBuf],
    manifests: &HashMap<PathBuf, Option<String>>,
) -> Option<String> {
    let root = roots
        .iter()
        .filter(|candidate| path.starts_with(candidate))
        .max_by_key(|candidate| candidate.components().count())?;
    let module = manifests.get(root).cloned().flatten();
    let rel = path.parent()?.strip_prefix(root).ok()?;
    let suffix = no_mistakes_invocation::RepoPath::slash_os_display(rel);
    match (module, suffix.as_str()) {
        (Some(module), "") => Some(module),
        (Some(module), suffix) => Some(format!("{module}/{suffix}")),
        (None, "") => root
            .file_name()
            .map(|name| no_mistakes_invocation::RepoPath::slash_os_display(Path::new(name))),
        (None, suffix) => Some(suffix.to_string()),
    }
}
