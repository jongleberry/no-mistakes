//! Go module boundary ownership for configured module roots.
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::GoWorkFile;
use crate::fx::PathSet;
use std::path::{Path, PathBuf};

#[path = "go_module_deps.rs"]
mod deps;

/// Precomputed `go.mod` directories, configured module roots, root `go.work`
/// `use` entries, and local `replace` targets collected for one request.
#[derive(Clone, Debug, Default)]
pub struct GoModuleBoundaries {
    manifests: PathSet,
    configured_roots: PathSet,
    go_work_uses: PathSet,
    local_replaces: PathSet,
    unreadable_go_work: bool,
    unreadable_replaces: bool,
}

impl GoModuleBoundaries {
    /// Scans `visible_paths` once for `go.mod` parent directories, normalizes
    /// `modules`, and collects `go.work` `use` entries and local `replace`
    /// targets from root `go.work`, every configured module's `go.mod`, and
    /// every `use` module's `go.mod`.
    pub fn new(
        root: &Path,
        modules: &[String],
        visible_paths: &[PathBuf],
        sources: Option<&SourceStore>,
        go_work: Option<&Result<GoWorkFile, String>>,
    ) -> Self {
        let norm_root = normalize_path(root);
        let manifests: PathSet = visible_paths
            .iter()
            .filter(|file| file.file_name().is_some_and(|name| name == "go.mod"))
            .filter_map(|file| file.parent().map(normalize_path))
            .collect();
        let configured_roots: PathSet = modules
            .iter()
            .map(|entry| normalize_path(&crate::config::resolve(root, Path::new(entry))))
            .collect();
        let gw = deps::read_go_work_info(root, go_work);
        let (local_replaces, unreadable_replaces) = deps::collect_local_replaces(
            &norm_root,
            &configured_roots,
            &gw.uses,
            &manifests,
            sources,
            gw.local_replaces,
            gw.unreadable_replace,
        );
        Self {
            manifests,
            configured_roots,
            go_work_uses: gw.uses,
            local_replaces,
            unreadable_go_work: gw.unreadable_go_work,
            unreadable_replaces,
        }
    }

    /// Reads root `go.work` (when present alongside any `go.mod`) and builds
    /// module boundaries using `sources`. Used when prepared test projects are absent.
    pub fn from_sources(
        root: &Path,
        modules: &[String],
        visible_paths: &[PathBuf],
        sources: &SourceStore,
    ) -> Self {
        let go_work = deps::read_root_go_work(root, visible_paths, sources);
        Self::new(
            root,
            modules,
            visible_paths,
            Some(sources),
            go_work.as_ref(),
        )
    }

    /// Whether `path` lies inside a configured module without crossing an
    /// unrelated nested `go.mod`.
    pub fn contains(&self, path: &Path) -> bool {
        self.contains_with_override(path, |_| false)
    }

    /// Like [`Self::contains`], allowing `allow_manifest(dir)` to keep a nested
    /// `go.mod` directory (e.g. newly added or renamed) owned by an enclosing module.
    pub fn contains_with_override(
        &self,
        path: &Path,
        mut allow_manifest: impl FnMut(&Path) -> bool,
    ) -> bool {
        let normalized = normalize_path(path);
        for dir in normalized.ancestors().skip(1) {
            if self.configured_roots.contains(dir) {
                return true;
            }
            if self.manifests.contains(dir) {
                if self.parent_can_depend_on(dir) {
                    return true;
                }
                if !allow_manifest(dir) {
                    return false;
                }
            }
        }
        false
    }

    /// Whether `dir` has a strictly enclosing configured module root.
    pub fn has_configured_ancestor(&self, dir: &Path) -> bool {
        dir.ancestors()
            .skip(1)
            .any(|ancestor| self.configured_roots.contains(ancestor))
    }

    fn parent_can_depend_on(&self, nested_module: &Path) -> bool {
        if !self.has_configured_ancestor(nested_module) {
            return false;
        }
        self.unreadable_go_work
            || self.unreadable_replaces
            || self.go_work_uses.contains(nested_module)
            || self.local_replaces.contains(nested_module)
    }

    /// Returns the deepest ancestor of `normalized_path` that contains a `go.mod`.
    pub fn nearest_manifest<'a>(&self, normalized_path: &'a Path) -> Option<&'a Path> {
        normalized_path
            .ancestors()
            .skip(1)
            .find(|dir| self.manifests.contains(*dir))
    }

    /// Whether `normalized_path` belongs to `project_root` without crossing an
    /// unrelated nested `go.mod`. Modules listed in root `go.work` stay visible
    /// to the enclosing project even when `tests.go.workspace` is off.
    pub fn owns_normalized_project(
        &self,
        normalized_path: &Path,
        nearest_manifest: Option<&Path>,
        project_root: &Path,
    ) -> bool {
        normalized_path
            .parent()
            .is_some_and(|parent| parent.starts_with(project_root))
            && nearest_manifest.is_none_or(|manifest| {
                project_root.starts_with(manifest)
                    || self.unreadable_go_work
                    || self.go_work_uses.contains(manifest)
            })
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "go_module_owner_tests.rs"]
mod tests;
