use super::config;
use no_mistakes_core::codebase::dependencies::graph::GraphFiles;
use no_mistakes_core::codebase::ts_resolver::{normalize_path, ImportResolution};
use std::path::{Path, PathBuf};

#[cfg(test)]
#[path = "standalone/tests/imported_helpers.rs"]
pub(super) mod imported_helpers;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "standalone/tests/legacy.rs"]
pub(super) mod legacy;
#[cfg(test)]
#[path = "standalone/tests/setup_mocks.rs"]
mod setup_mocks;

pub(super) fn resolve_one(
    specifier: &str,
    file: &Path,
    resolver: &dyn ImportResolution,
    graph_files: Option<&GraphFiles>,
) -> PathBuf {
    resolver
        .resolve(specifier, file)
        .map(|path| remap_resolved_path(graph_files, path))
        .unwrap_or_else(|| PathBuf::from(specifier))
}

/// Keep resolver results in the lexical namespace owned by the dependency
/// graph. A scoped resolver may return a canonical target through a symlinked
/// package root, while graph nodes and discovered manual mocks retain the
/// caller-visible lexical path.
pub(crate) fn remap_resolved_path(graph_files: Option<&GraphFiles>, path: PathBuf) -> PathBuf {
    graph_files
        .and_then(|files| files.visible_path_for_rules(&path).map(Path::to_path_buf))
        .unwrap_or(path)
}

pub(crate) fn matching_test_files_with_filter(
    root: &Path,
    files: &[PathBuf],
    filter: &config::TestFilter,
) -> Vec<PathBuf> {
    files
        .iter()
        .filter(|file| no_mistakes_core::codebase::dependencies::extract::is_indexable(file))
        .filter(|file| {
            filter.is_match(&no_mistakes_core::codebase::ts_source::relative_slash_path(
                root, file,
            ))
        })
        .map(|file| normalize_path(file))
        .collect()
}
