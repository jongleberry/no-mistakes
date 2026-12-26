use super::{ClassifiedPath, FileClassification, FileId, FileInventory};
use std::hash::BuildHasher;
use std::path::{Path, PathBuf};

impl FileInventory {
    pub(crate) fn as_paths(&self) -> &[PathBuf] {
        self.paths.as_slice()
    }

    /// Build an identity map from already-normalized keys without filesystem
    /// classification. Collectors that already hold a request inventory should
    /// reuse that inventory instead of calling this.
    pub(crate) fn from_lookup_paths(paths: impl IntoIterator<Item = PathBuf>) -> Self {
        Self::from_classified_paths(
            paths
                .into_iter()
                .map(|path| ClassifiedPath {
                    path,
                    classification: FileClassification::default(),
                })
                .collect(),
        )
    }
}

impl FileInventory {
    // One candidate per bucket, with no duplicate path storage or probe chains.
    // Empty slots prove absence. Occupied slots require an exact byte check.
    pub(super) fn index_paths(paths: &[PathBuf]) -> Box<[FileId]> {
        // The inventory length fits u32, so MAX can never be a valid index.
        let mut slots = vec![FileId(u32::MAX); (paths.len() * 2).next_power_of_two()];
        for (index, path) in paths.iter().enumerate() {
            let slot = Self::slot(path, slots.len());
            slots[slot] = FileId(index as u32);
        }
        slots.into_boxed_slice()
    }

    pub(super) fn slot(path: &Path, capacity: usize) -> usize {
        rustc_hash::FxBuildHasher.hash_one(path.as_os_str()) as usize & (capacity - 1)
    }
}
