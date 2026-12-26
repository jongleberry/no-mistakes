use super::read::once_lock_slot;
use super::{resolve_path_preserving_symlinks, FileId, SourceReadOutcome, SourceStore};
use std::cell::Cell;
use std::path::Path;
use std::sync::Arc;

impl SourceStore {
    #[doc(hidden)]
    pub fn read(&self, id: FileId) -> Option<SourceReadOutcome> {
        let path = self.inventory.path(id)?;
        let slot = self.reads.get(id.index())?;
        self.increment("source.requests", 1);
        let physical_read = Cell::new(false);
        let result = slot
            .get_or_init(|| {
                physical_read.set(true);
                self.record_source_read(path);
                match self.read_utf8_observed(path) {
                    Ok(source) => {
                        self.increment("source.bytes", source.len() as u64);
                        Ok(source)
                    }
                    Err(error) => {
                        self.increment("source.read_errors", 1);
                        Err(Arc::new(error))
                    }
                }
            })
            .clone();
        if !physical_read.get() {
            self.increment("source.cache_hits", 1);
        }
        Some(result)
    }

    #[doc(hidden)]
    pub fn read_path(&self, path: &Path) -> SourceReadOutcome {
        if let Some(id) = self.inventory.id_for_normalized_path(path) {
            return self.read(id).expect("inventory IDs resolve");
        }
        let path = resolve_path_preserving_symlinks(path);
        if let Some(id) = self.inventory.id_for_normalized_path(&path) {
            return self.read(id).expect("inventory IDs resolve");
        }
        let cell = once_lock_slot(&self.supplemental_reads, path.clone());
        self.increment("source.requests", 1);
        let physical_read = Cell::new(false);
        let result = cell
            .get_or_init(|| {
                physical_read.set(true);
                self.record_source_read(&path);
                match self.read_utf8_observed(&path) {
                    Ok(source) => {
                        self.increment("source.bytes", source.len() as u64);
                        Ok(source)
                    }
                    Err(error) => {
                        self.increment("source.read_errors", 1);
                        Err(Arc::new(error))
                    }
                }
            })
            .clone();
        if !physical_read.get() {
            self.increment("source.cache_hits", 1);
        }
        result
    }
}
