use super::once_lock_slot;
use super::FileInventory;
use dashmap::DashMap;
use std::path::{Path, PathBuf};
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

pub(super) type ValidatedPathCache = DashMap<(PathBuf, PathBuf), Arc<OnceLock<Option<PathBuf>>>>;

type CanonicalRootSlot = Arc<OnceLock<Result<PathBuf, Arc<std::io::Error>>>>;
type WorkflowPathSlot = Arc<OnceLock<Result<bool, Arc<std::io::Error>>>>;

#[derive(Default)]
pub(super) struct WorkflowPathCache {
    roots: DashMap<PathBuf, CanonicalRootSlot>,
    paths: DashMap<(PathBuf, PathBuf), WorkflowPathSlot>,
    #[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
    root_resolutions: AtomicUsize,
    #[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
    path_resolutions: AtomicUsize,
}

impl WorkflowPathCache {
    pub(super) fn canonical_root(&self, root: &Path) -> Result<PathBuf, Arc<std::io::Error>> {
        let key = root.to_path_buf();
        let cell = once_lock_slot(&self.roots, key.clone());
        cell.get_or_init(|| {
            #[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
            self.root_resolutions.fetch_add(1, Ordering::Relaxed);
            std::fs::canonicalize(&key).map_err(Arc::new)
        })
        .clone()
    }

    pub(super) fn workflow_in_root(
        &self,
        root: &Path,
        path: &Path,
    ) -> Result<bool, Arc<std::io::Error>> {
        let key = (root.to_path_buf(), path.to_path_buf());
        let cell = once_lock_slot(&self.paths, key.clone());
        cell.get_or_init(|| {
            let canonical_root = self.canonical_root(&key.0)?;
            #[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
            self.path_resolutions.fetch_add(1, Ordering::Relaxed);
            let canonical_path = std::fs::canonicalize(&key.1).map_err(Arc::new)?;
            Ok(canonical_path.starts_with(canonical_root))
        })
        .clone()
    }

    #[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
    pub(super) fn root_resolution_count(&self) -> usize {
        self.root_resolutions.load(Ordering::Relaxed)
    }

    #[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
    pub(super) fn path_resolution_count(&self) -> usize {
        self.path_resolutions.load(Ordering::Relaxed)
    }
}

pub(super) fn validated_regular_path(
    inventory: &FileInventory,
    validations: &ValidatedPathCache,
    workflow_paths: &WorkflowPathCache,
    root: &Path,
    candidate: &Path,
) -> Option<PathBuf> {
    if inventory
        .classification_for_path(candidate)
        .is_some_and(super::super::FileClassification::target_is_file)
    {
        return Some(candidate.to_path_buf());
    }
    let key = (root.to_path_buf(), candidate.to_path_buf());
    let cell = once_lock_slot(validations, key.clone());
    cell.get_or_init(|| {
        let canonical_root = workflow_paths.canonical_root(&key.0).ok()?;
        let canonical_candidate = std::fs::canonicalize(&key.1).ok()?;
        let metadata = std::fs::metadata(&canonical_candidate).ok()?;
        (canonical_candidate.starts_with(canonical_root) && metadata.is_file())
            .then_some(key.1.clone())
    })
    .clone()
}
