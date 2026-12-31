//! Go module boundary ownership for configured module roots.
use crate::codebase::ts_resolver::normalize_path;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Returns whether `path` lies inside a configured Go module without crossing
/// a nested unconfigured `go.mod` boundary.
pub fn in_configured_go_module(
    path: &Path,
    root: &Path,
    modules: &[String],
    visible_paths: &[PathBuf],
) -> bool {
    let normalized = normalize_path(path);
    let roots: Vec<PathBuf> = modules
        .iter()
        .map(|entry| normalize_path(&crate::config::resolve(root, Path::new(entry))))
        .collect();
    let manifests: BTreeSet<PathBuf> = visible_paths
        .iter()
        .filter(|file| file.file_name().is_some_and(|name| name == "go.mod"))
        .filter_map(|file| file.parent().map(normalize_path))
        .collect();
    super::in_module(&normalized, &roots, |dir| manifests.contains(dir))
}
