use super::once_lock_slot;
use super::FileInventory;
use dashmap::DashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

pub(super) type ValidatedPathCache = DashMap<(PathBuf, PathBuf), Arc<OnceLock<Option<PathBuf>>>>;

pub(super) fn validated_regular_path(
    inventory: &FileInventory,
    validations: &ValidatedPathCache,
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
        let canonical_root = std::fs::canonicalize(&key.0).ok()?;
        let canonical_candidate = std::fs::canonicalize(&key.1).ok()?;
        let metadata = std::fs::metadata(&canonical_candidate).ok()?;
        (canonical_candidate.starts_with(canonical_root) && metadata.is_file())
            .then_some(key.1.clone())
    })
    .clone()
}

pub(super) type WorkflowPathCache =
    DashMap<(PathBuf, PathBuf), Arc<OnceLock<Result<bool, Arc<std::io::Error>>>>>;

pub(super) fn workflow_in_root(
    cache: &WorkflowPathCache,
    root: &Path,
    path: &Path,
) -> Result<bool, Arc<std::io::Error>> {
    let key = (root.to_path_buf(), path.to_path_buf());
    let cell = once_lock_slot(cache, key.clone());
    cell.get_or_init(|| {
        let root = std::fs::canonicalize(&key.0).map_err(Arc::new)?;
        let path = std::fs::canonicalize(&key.1).map_err(Arc::new)?;
        Ok(path.starts_with(root))
    })
    .clone()
}
