//! Targets that a path names, without the extensions that an import may leave out.

use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::dependencies::graph::GraphFiles;
use crate::codebase::ts_resolver::{module_url_candidates, normalize_path, ScopedImportResolver};
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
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
/// The scope needs them for their own imports. Any other file has none, and its
/// `resource` edge does not depend on the scope.
pub(super) fn module_url_scripts<'a>(
    importer: &'a Path,
    facts: &'a TsFileFacts,
    resolver: &'a ScopedImportResolver<'_>,
    workspace: &'a IndexedWorkspaceMap,
    lookup: &'a GraphFiles,
) -> impl Iterator<Item = PathBuf> + 'a {
    facts.resource_calls.iter().filter_map(move |call| {
        let paths = module_url_candidates(call, importer, resolver, workspace);
        let found = paths.iter().find_map(|path| lookup.visible_path(path))?;
        is_indexable(found).then(|| found.to_path_buf())
    })
}
