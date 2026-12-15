use super::{ClassifiedPath, FileClassification, FileInventory};
use std::path::PathBuf;

impl FileInventory {
    pub(crate) fn from_test_classifications(entries: Vec<(PathBuf, FileClassification)>) -> Self {
        Self::from_classified_paths(
            entries
                .into_iter()
                .map(|(path, classification)| ClassifiedPath {
                    path,
                    classification,
                })
                .collect(),
        )
    }
}
