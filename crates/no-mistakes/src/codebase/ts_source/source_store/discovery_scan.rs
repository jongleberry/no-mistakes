use super::policy::LISTED;
use super::{resolve_path_preserving_symlinks, SourceReadOutcome, SourceStore};
use memchr::memmem::Finder;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

const CHUNK_SIZE: usize = 64 * 1024;

impl SourceStore {
    /// Search a file for `needle` without retaining its contents in the store.
    /// Already-cached contents are searched in memory; read failures are
    /// recorded in `skipped` just like `read_for_discovery`.
    pub(crate) fn contains_for_discovery(
        sources: Option<&Self>,
        path: &Path,
        needle: &[u8],
    ) -> io::Result<bool> {
        let Some(store) = sources else {
            return file_contains_bytes(path, needle);
        };
        store
            .contains_bytes_without_caching(path, needle)
            .inspect_err(|error| {
                store.skip(path, io::Error::other(error.to_string()));
            })
    }

    fn contains_bytes_without_caching(&self, path: &Path, needle: &[u8]) -> io::Result<bool> {
        let resolved = if self.inventory.id_for_normalized_path(path).is_some() {
            path.to_path_buf()
        } else {
            resolve_path_preserving_symlinks(path)
        };
        if let Some(outcome) = self.cached_outcome(&resolved) {
            self.increment("source.requests", 1);
            self.increment("source.cache_hits", 1);
            return outcome_contains_bytes(&outcome, needle);
        }
        if self.listed(&resolved) {
            return Err(io::Error::other(LISTED));
        }
        if let Some(outcome) = self
            .physical
            .as_deref()
            .and_then(|raw| raw.cached_outcome(&resolved))
        {
            self.increment("source.requests", 1);
            self.increment("source.cache_hits", 1);
            return outcome_contains_bytes(&outcome, needle);
        }
        self.increment("source.requests", 1);
        let backing = self.physical.as_deref().unwrap_or(self);
        backing.record_source_read(&resolved);
        let result = match &backing.observer {
            Some(observer) => observer.trace_source_read(|| file_contains_bytes(&resolved, needle)),
            None => file_contains_bytes(&resolved, needle),
        };
        if result.is_err() {
            backing.increment("source.read_errors", 1);
        }
        result
    }

    fn cached_outcome(&self, resolved: &Path) -> Option<SourceReadOutcome> {
        if let Some(id) = self.inventory.id_for_normalized_path(resolved) {
            return self.reads.get(id.index())?.get().cloned();
        }
        self.supplemental_reads
            .get(resolved)
            .and_then(|slot| slot.get().cloned())
    }
}

fn outcome_contains_bytes(outcome: &SourceReadOutcome, needle: &[u8]) -> io::Result<bool> {
    let finder = Finder::new(needle);
    match outcome {
        Ok(text) => Ok(finder.find(text.as_bytes()).is_some()),
        Err(error) => {
            if let Some(invalid) = error
                .get_ref()
                .and_then(|inner| inner.downcast_ref::<std::string::FromUtf8Error>())
            {
                Ok(finder.find(invalid.as_bytes()).is_some())
            } else {
                Err(io::Error::new(error.kind(), error.to_string()))
            }
        }
    }
}

fn file_contains_bytes(path: &Path, needle: &[u8]) -> io::Result<bool> {
    reader_contains_bytes(File::open(path)?, needle, CHUNK_SIZE)
}

pub(super) fn reader_contains_bytes<R: Read>(
    mut reader: R,
    needle: &[u8],
    chunk_size: usize,
) -> io::Result<bool> {
    if needle.is_empty() {
        return Ok(true);
    }
    let overlap = needle.len() - 1;
    let finder = Finder::new(needle);
    let mut buf = vec![0u8; overlap + chunk_size.max(1)];
    let mut carry = 0;
    loop {
        let read = match reader.read(&mut buf[carry..]) {
            Ok(0) => return Ok(false),
            Ok(n) => n,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        let valid = carry + read;
        if finder.find(&buf[..valid]).is_some() {
            return Ok(true);
        }
        if overlap > 0 {
            let keep = valid.min(overlap);
            buf.copy_within(valid - keep..valid, 0);
            carry = keep;
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "discovery_scan_tests.rs"]
mod tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "discovery_scan_store_tests.rs"]
mod store_tests;
