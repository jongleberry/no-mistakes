use super::SourceStore;
use std::path::{Path, PathBuf};

impl SourceStore {
    pub(crate) fn guard_workflows(&self, paths: impl IntoIterator<Item = PathBuf>) {
        for path in paths {
            self.guarded_workflows
                .insert(super::super::normalize_discovery_path(&path));
        }
    }

    pub(crate) fn workflow_is_guarded(&self, path: &Path) -> bool {
        self.guarded_workflows
            .contains(&super::super::normalize_discovery_path(path))
    }

    pub(crate) fn workflow_in_root(
        &self,
        root: &Path,
        path: &Path,
    ) -> Result<bool, std::sync::Arc<std::io::Error>> {
        self.workflow_paths.workflow_in_root(root, path)
    }

    #[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
    pub(crate) fn workflow_root_resolution_count(&self) -> usize {
        self.workflow_paths.root_resolution_count()
    }

    #[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
    pub(crate) fn workflow_path_resolution_count(&self) -> usize {
        self.workflow_paths.path_resolution_count()
    }

    pub(crate) fn is_workflow_path(root: &Path, path: &Path) -> bool {
        let Ok(rel) =
            path.strip_prefix(crate::config::resolve(root, Path::new(".github/workflows")))
        else {
            return false;
        };
        rel.components().count() == 1
            && matches!(
                rel.extension().and_then(|ext| ext.to_str()),
                Some("yml" | "yaml")
            )
    }

    /// Validate a lexical candidate once for suppression consumers. Regular
    /// inventory entries and registered snapshot paths need no containment
    /// fallback; symlinks and other supplemental paths do.
    pub(crate) fn guarded_regular_path(&self, root: &Path, candidate: &Path) -> Option<PathBuf> {
        if self.workflow_is_guarded(candidate)
            && !self.workflow_in_root(root, candidate).unwrap_or(false)
        {
            return None;
        }
        self.validated_regular_path(root, candidate)
    }

    pub(crate) fn validated_regular_path(&self, root: &Path, candidate: &Path) -> Option<PathBuf> {
        let normalized = super::super::normalize_discovery_path(candidate);
        if self.trusted_regular_paths.contains(&normalized) {
            return Some(candidate.to_path_buf());
        }
        let validated = super::validation::validated_regular_path(
            &self.inventory,
            &self.validated_regular_paths,
            &self.workflow_paths,
            root,
            candidate,
        )?;
        if self
            .inventory
            .id_for_normalized_path(&normalized)
            .and_then(|id| self.reads[id.index()].get())
            .is_some()
        {
            return Some(candidate.to_path_buf());
        }
        Some(validated)
    }

    /// Trust exact regular files that came from an immutable discovery
    /// snapshot but sit outside this store's request-root inventory.
    pub(crate) fn register_trusted_regular_paths(
        &self,
        paths: &[PathBuf],
        trusted_roots: &[PathBuf],
    ) {
        let canonical_roots = trusted_roots
            .iter()
            .filter_map(|root| std::fs::canonicalize(root).ok())
            .collect::<Vec<_>>();
        for path in paths {
            let Some(file_type) = std::fs::symlink_metadata(path)
                .ok()
                .map(|meta| meta.file_type())
            else {
                continue;
            };
            let trusted_file = file_type.is_file()
                || (file_type.is_symlink()
                    && std::fs::canonicalize(path).ok().is_some_and(|target| {
                        target.is_file()
                            && canonical_roots.iter().any(|root| target.starts_with(root))
                    }));
            if trusted_file {
                self.trusted_regular_paths
                    .insert(super::super::normalize_discovery_path(path));
            }
        }
    }

    pub(crate) fn trusted_regular_path(&self, candidate: &Path) -> Option<PathBuf> {
        let normalized = super::super::normalize_discovery_path(candidate);
        self.trusted_regular_paths
            .contains(&normalized)
            .then(|| candidate.to_path_buf())
    }
}
