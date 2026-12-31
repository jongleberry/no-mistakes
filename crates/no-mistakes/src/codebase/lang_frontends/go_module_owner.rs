//! Go module boundary ownership for configured module roots.
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use crate::fx::{FxHashMap, PathSet};
use no_mistakes_invocation::RepoPath;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[path = "go_module_deps.rs"]
mod deps;

/// Precomputed `go.mod` directories, configured module roots, root `go.work`
/// `use` entries, and parent local `replace` targets for one request.
#[derive(Clone, Debug, Default)]
pub struct GoModuleBoundaries {
    manifests: PathSet,
    configured_roots: PathSet,
    go_work_uses: PathSet,
    unreadable_go_work: bool,
    parent_replaces: FxHashMap<PathBuf, PathSet>,
    unreadable_parent_manifests: PathSet,
}

impl GoModuleBoundaries {
    /// Scans `visible_paths` once for `go.mod` parent directories, normalizes
    /// `modules`, and records root `go.work` `use` entries and parent `go.mod`
    /// local `replace` targets so nested modules a parent can depend on retain fallback.
    pub fn new(
        root: &Path,
        modules: &[String],
        visible_paths: &[PathBuf],
        sources: Option<&SourceStore>,
        go_work: Option<&Result<BTreeSet<RepoPath>, String>>,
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
        let (go_work_uses, unreadable_go_work) = deps::read_go_work_uses(root, go_work);
        let (parent_replaces, unreadable_parent_manifests) =
            deps::collect_parent_replaces(&norm_root, &configured_roots, &manifests, sources);
        Self {
            manifests,
            configured_roots,
            go_work_uses,
            unreadable_go_work,
            parent_replaces,
            unreadable_parent_manifests,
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
    /// unrelated nested `go.mod`. A nested module stays in scope when root
    /// `go.work` lists it or a configured ancestor `go.mod` replaces into it.
    pub fn contains(&self, path: &Path) -> bool {
        let normalized = normalize_path(path);
        for dir in normalized.ancestors().skip(1) {
            if self.configured_roots.contains(dir) {
                return true;
            }
            if self.manifests.contains(dir) {
                return self.parent_can_depend_on(dir);
            }
        }
        false
    }

    fn parent_can_depend_on(&self, nested_module: &Path) -> bool {
        let mut parents = nested_module
            .ancestors()
            .skip(1)
            .filter(|ancestor| self.configured_roots.contains(*ancestor))
            .peekable();
        if parents.peek().is_none() {
            return false;
        }
        if self.unreadable_go_work || self.go_work_uses.contains(nested_module) {
            return true;
        }
        parents.any(|parent| {
            self.unreadable_parent_manifests.contains(parent)
                || self
                    .parent_replaces
                    .get(parent)
                    .is_some_and(|targets| targets.contains(nested_module))
        })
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

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "go_module_owner_tests.rs"]
mod tests;
