//! The import path of a Go file's package.
use super::super::facts::LangFactMap;
use super::super::source_text::{read_manifest, SourceLanguage};
use crate::codebase::ts_source::SourceStore;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// The module that the `go.mod` in `folder` names: `None` without that file,
/// and `Some(None)` when it cannot be read or names no module.
fn read_go_module(
    folder: &Path,
    sources: &SourceStore,
    unread: &mut Vec<PathBuf>,
) -> Option<Option<String>> {
    let manifest = crate::config::resolve(folder, Path::new("go.mod"));
    match read_manifest(manifest, SourceLanguage::Go, sources) {
        Ok(source) => source.map(|source| {
            source.lines().find_map(|line| {
                line.trim_start()
                    .strip_prefix("module")
                    .filter(|rest| rest.starts_with([' ', '\t']))
                    .map(|value| value.split("//").next().unwrap_or(value).trim())
                    .map(|value| value.trim_matches('"').to_string())
            })
        }),
        Err(path) => {
            unread.push(path);
            Some(None)
        }
    }
}

/// The import path of a listed folder: the module line of the nearest `go.mod`
/// at or above it, within `repository`, and the folder below that file. Unknown
/// when that file gives no module: one further up does not name the folder.
pub(crate) fn folder_import_path(
    folder: &Path,
    repository: &Path,
    sources: &SourceStore,
    unread: &mut Vec<PathBuf>,
) -> Option<String> {
    let (above, module) = folder
        .ancestors()
        .take_while(|above| above.starts_with(repository))
        .find_map(|above| Some((above, read_go_module(above, sources, unread)?)))?;
    let module = module?;
    let below = folder.strip_prefix(above).ok()?;
    let below = no_mistakes_invocation::RepoPath::slash_os_display(below);
    Some(match below.as_str() {
        "" => module,
        below => format!("{module}/{below}"),
    })
}

/// A package below `vendor/`: the folder that holds that `vendor/`, and the
/// import path, which is the path after it.
fn vendored_package<'a>(path: &'a Path, repository: &Path) -> Option<(&'a Path, String)> {
    let folder = path.parent()?;
    let vendor = folder
        .ancestors()
        .skip(1)
        .take_while(|above| above.starts_with(repository))
        .find(|above| above.file_name().is_some_and(|name| name == "vendor"))?;
    let imported = folder.strip_prefix(vendor).ok()?;
    let imported = no_mistakes_invocation::RepoPath::slash_os_display(imported);
    Some((vendor.parent()?, imported))
}

/// The module of a vendored file. Two folders can vendor one import path, so
/// the copy's own folder names it.
pub(super) fn vendored_module(path: &Path, repository: &Path) -> Option<String> {
    vendored_package(path, repository)?;
    let folder = path.parent()?.strip_prefix(repository).ok()?;
    Some(no_mistakes_invocation::RepoPath::slash_os_display(folder))
}

/// Every vendored copy of each import path, by the folder whose `vendor/` it is.
pub(super) fn vendored_modules(
    facts: &LangFactMap,
    repository: &Path,
) -> BTreeMap<String, BTreeMap<PathBuf, String>> {
    let mut copies = BTreeMap::<_, BTreeMap<_, _>>::new();
    for file in facts.files.values() {
        let package = vendored_package(&file.path, repository);
        if let Some(((owner, imported), module)) = package.zip(file.module.clone()) {
            let by_owner = copies.entry(imported).or_default();
            by_owner.insert(owner.to_path_buf(), module);
        }
    }
    copies
}

impl LangFactMap {
    /// The modules that `import` reaches from the file `importer`, for every Go
    /// edge. A vendored copy is reached only from below its `vendor/`, the
    /// nearest one first. A module that no `go.mod` names is known by its folder
    /// alone, so where no package has exactly the path, every such folder that
    /// ends it is reached.
    pub(crate) fn go_modules<'a>(&'a self, importer: &Path, import: &'a str) -> Vec<&'a str> {
        let vendored = self.vendored_modules.get(import).and_then(|copies| {
            let mut above = importer.ancestors();
            above.find_map(|folder| copies.get(folder))
        });
        let named = (self.files_by_module.contains_key(import)
            && !self.suffix_modules.contains(import))
        .then_some(import);
        let exact: Vec<_> = vendored
            .map(String::as_str)
            .into_iter()
            .chain(named)
            .collect();
        if !exact.is_empty() {
            return exact;
        }
        let starts =
            std::iter::once(0).chain(import.match_indices('/').map(|(offset, _)| offset + 1));
        let suffixes = starts.map(|start| &import[start..]);
        suffixes
            .filter(|suffix| self.suffix_modules.contains(*suffix))
            .collect()
    }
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
        .filter(|file| vendored_package(&file.path, repository).is_none())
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
