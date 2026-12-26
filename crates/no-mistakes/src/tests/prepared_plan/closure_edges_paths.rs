//! Targets that a path names, without the extensions that an import may leave out.

use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::dependencies::graph::GraphFiles;
use crate::codebase::ts_resolver::{
    emitted_module_paths, module_url_candidates, normalize_path, ScopedImportResolver,
};
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use std::path::{Path, PathBuf};

pub(super) fn jest_targets(
    specifier: &str,
    projects: &[Vec<
        crate::integration_tests::test_config::jest::mapper::CompiledModuleNameMapping,
    >],
    lookup: &GraphFiles,
) -> Vec<PathBuf> {
    use crate::integration_tests::test_config::jest::mapper::{
        apply_compiled_mapper, resolve_path_with_extensions,
    };
    projects
        .iter()
        .filter_map(|mapper| {
            apply_compiled_mapper(mapper, specifier)
                .into_iter()
                .find_map(|mapped| {
                    resolve_path_with_extensions(Path::new(&mapped), |candidate| {
                        lookup.visible_path(candidate).is_some()
                    })
                })
        })
        .collect()
}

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
    resolver: &'a ScopedImportResolver<'_>,
    workspace: &'a IndexedWorkspaceMap,
    lookup: &'a GraphFiles,
) -> impl Iterator<Item = PathBuf> + 'a {
    let targets = facts.resource_calls.iter().flat_map(move |call| {
        let places = module_url_candidates(call, importer, resolver, workspace);
        let mut found = places.iter().map(|place| {
            let paths = emitted_module_paths(place);
            let visible = paths.iter().filter_map(|path| lookup.visible_path(path));
            visible.map(Path::to_path_buf).collect::<Vec<_>>()
        });
        found.find(|files| !files.is_empty()).unwrap_or_default()
    });
    targets.filter(|path| is_indexable(path))
}
