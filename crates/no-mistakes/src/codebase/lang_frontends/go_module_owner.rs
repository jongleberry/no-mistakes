//! Go module boundary ownership for configured module roots.
use crate::codebase::ts_resolver::normalize_path;
use crate::fx::PathSet;
use std::path::{Path, PathBuf};

/// Precomputed `go.mod` directories and normalized configured module roots for one request.
#[derive(Clone, Debug, Default)]
pub struct GoModuleBoundaries {
    manifests: PathSet,
    configured_roots: PathSet,
}

impl GoModuleBoundaries {
    /// Scans `visible_paths` once for `go.mod` parent directories and normalizes `modules`.
    pub fn new(root: &Path, modules: &[String], visible_paths: &[PathBuf]) -> Self {
        let manifests = visible_paths
            .iter()
            .filter(|file| file.file_name().is_some_and(|name| name == "go.mod"))
            .filter_map(|file| file.parent().map(normalize_path))
            .collect();
        let configured_roots = modules
            .iter()
            .map(|entry| normalize_path(&crate::config::resolve(root, Path::new(entry))))
            .collect();
        Self {
            manifests,
            configured_roots,
        }
    }

    /// Whether `path` lies inside a configured module without crossing an unconfigured `go.mod`.
    pub fn contains(&self, path: &Path) -> bool {
        let normalized = normalize_path(path);
        for dir in normalized.ancestors().skip(1) {
            if self.configured_roots.contains(dir) {
                return true;
            }
            if self.manifests.contains(dir) {
                return false;
            }
        }
        false
    }

    /// Returns the deepest ancestor of `normalized_path` that contains a `go.mod`.
    pub fn nearest_manifest<'a>(&self, normalized_path: &'a Path) -> Option<&'a Path> {
        normalized_path
            .ancestors()
            .skip(1)
            .find(|dir| self.manifests.contains(*dir))
    }

    /// Whether `normalized_path` belongs to `project_root` without crossing a nested `go.mod`.
    pub fn owns_normalized_project(
        normalized_path: &Path,
        nearest_manifest: Option<&Path>,
        project_root: &Path,
    ) -> bool {
        normalized_path
            .parent()
            .is_some_and(|parent| parent.starts_with(project_root))
            && nearest_manifest.is_none_or(|manifest| project_root.starts_with(manifest))
    }
}
