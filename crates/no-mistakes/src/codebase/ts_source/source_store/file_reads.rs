use super::read::once_lock_slot;
use super::{resolve_path_preserving_symlinks, FileId, SourceReadOutcome, SourceStore};
use std::cell::Cell;
use std::path::Path;
use std::sync::Arc;

use super::policy::{minified_error, packed, size_error};

impl SourceStore {
    /// Seed explicit module inputs before the request starts collecting facts.
    pub(crate) fn seed_module(&self, path: &Path, text: &str) -> anyhow::Result<()> {
        let path = resolve_path_preserving_symlinks(path);
        let value = Ok(Arc::from(text));
        let result = match self.inventory.id_for_normalized_path(&path) {
            Some(id) => self.reads[id.index()].set(value),
            None => once_lock_slot(&self.supplemental_reads, path.clone()).set(value),
        };
        anyhow::ensure!(
            result.is_ok(),
            "Duplicate module source: {}",
            path.display()
        );
        Ok(())
    }

    // Different report policies share the immutable physical bytes. A rejected
    // path or size never asks the backing store to load the payload.
    pub(super) fn projected_read(&self, path: &Path, raw: &Self) -> super::SourceReadOutcome {
        let (limit, minified) = self.constraints(path).map_err(std::sync::Arc::new)?;
        if limit != 0 && std::fs::metadata(path).is_ok_and(|meta| meta.len() > limit) {
            return Err(std::sync::Arc::new(self.skip(path, size_error(limit))));
        }
        if minified && raw.packed_sample(path)? {
            return Err(Arc::new(self.skip(path, minified_error())));
        }
        let result = raw.read_path(path);
        let bytes = match &result {
            Ok(text) => Some(text.as_bytes()),
            Err(error) => error
                .get_ref()
                .and_then(|inner| inner.downcast_ref::<std::string::FromUtf8Error>())
                .map(|e| e.as_bytes()),
        };
        if minified && bytes.is_some_and(packed) {
            return Err(std::sync::Arc::new(self.skip(path, minified_error())));
        }
        result
    }

    fn load(&self, path: &Path) -> SourceReadOutcome {
        if let Some(raw) = &self.physical {
            return self.projected_read(path, raw);
        }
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
    }

    #[doc(hidden)]
    pub fn read(&self, id: FileId) -> Option<SourceReadOutcome> {
        let path = self.inventory.path(id)?;
        let slot = self.reads.get(id.index())?;
        self.increment("source.requests", 1);
        let physical_read = Cell::new(false);
        let result = slot
            .get_or_init(|| {
                physical_read.set(true);
                self.load(path)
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
                self.load(&path)
            })
            .clone();
        if !physical_read.get() {
            self.increment("source.cache_hits", 1);
        }
        result
    }
}
