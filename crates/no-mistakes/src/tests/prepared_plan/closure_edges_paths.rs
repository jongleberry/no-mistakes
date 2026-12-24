//! Targets that a path names, without module resolution.

use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::dependencies::graph::GraphFiles;
use crate::codebase::ts_resolver::{emitted_module_paths, normalize_path};
use crate::codebase::ts_source::facts::TsFileFacts;
use std::path::{Path, PathBuf};

pub(super) fn existing_relative_asset(importer: &Path, specifier: &str) -> Option<PathBuf> {
    let path_part = specifier.split(['?', '#']).next().unwrap_or(specifier);
    if !(path_part.starts_with("./") || path_part.starts_with("../")) {
        return None;
    }
    let candidate = normalize_path(&importer.parent()?.join(path_part));
    (!is_indexable(&candidate) && candidate.is_file()).then_some(candidate)
}

/// The scripts, such as workers, that `new URL("./file", import.meta.url)` names.
/// The scope needs them for their own imports. A script and the source that emits it
/// can both exist, and either can import more. Any other file has no imports, and
/// its `resource` edge does not depend on the scope.
pub(super) fn module_url_scripts<'a>(
    importer: &'a Path,
    facts: &'a TsFileFacts,
    lookup: &'a GraphFiles,
) -> impl Iterator<Item = PathBuf> + 'a {
    let urls = facts
        .resource_calls
        .iter()
        .filter_map(|call| call.module_url_path(importer));
    urls.filter(|path| is_indexable(path))
        .flat_map(|path| emitted_module_paths(&path))
        .filter_map(|path| lookup.visible_path(&path).map(Path::to_path_buf))
}
