//! Targets that a path names, without the extensions that an import may leave out.

use no_mistakes_core::codebase::dependencies::extract::is_indexable;
use no_mistakes_core::codebase::dependencies::graph::GraphFiles;
use no_mistakes_core::codebase::ts_resolver::{
    emitted_module_paths, module_url_candidates, normalize_path, ImportResolution,
};
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_core::codebase::workspace_resolution::IndexedWorkspaceMap;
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
    resolver: &'a dyn ImportResolution,
    workspace: &'a IndexedWorkspaceMap,
    lookup: &'a GraphFiles,
) -> impl Iterator<Item = PathBuf> + 'a {
    let targets = facts.resource_calls.iter().flat_map(move |call| {
        let places = module_url_candidates(call, importer, resolver, workspace);
        let possible = no_mistakes_core::codebase::ts_resolver::possible_module_url_paths(
            call, importer, resolver, workspace,
        );
        let visible_sources = |place: &PathBuf| {
            let paths = emitted_module_paths(place);
            let visible = paths.iter().filter_map(|path| lookup.visible_path(path));
            visible.map(Path::to_path_buf).collect::<Vec<_>>()
        };
        let mut targets = places
            .iter()
            .map(visible_sources)
            .find(|files| !files.is_empty())
            .unwrap_or_default();
        targets.extend(possible.iter().flat_map(visible_sources));
        targets
    });
    targets.filter(|path| is_indexable(path))
}
