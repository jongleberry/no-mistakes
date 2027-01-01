use super::SourceStore;
use crate::codebase::ts_source::FileInventory;
use dashmap::DashMap;
use no_mistakes_lockfile::keyed_diff::decode_by_bom;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

pub(super) type AnyEncodingSlots = DashMap<PathBuf, Arc<OnceLock<Option<Arc<str>>>>>;

pub(crate) fn is_csharp_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("cs"))
}

impl SourceStore {
    /// Read through a prepared store, or a one-file store when tests omit a session.
    #[doc(hidden)]
    pub fn read_prepared_or_open(sources: Option<&Self>, path: &Path) -> super::SourceReadOutcome {
        let read = |store: &Self| {
            if crate::codebase::dependencies::extract::is_indexable(path) {
                store.read_source_path(path)
            } else {
                store.read_path(path)
            }
        };
        match sources {
            Some(store) => read(store),
            None => read(&one_file_store(path)),
        }
    }

    /// Runner globs may name source outside the usual JS/TS extensions. Decode it
    /// like source and report failed reads even if the file never enters the graph.
    pub(crate) fn read_for_discovery(
        sources: Option<&Self>,
        path: &Path,
    ) -> super::SourceReadOutcome {
        let Some(store) = sources else {
            return one_file_store(path).read_source_path(path);
        };
        store.read_source_path(path).inspect_err(|error| {
            store.skip(path, std::io::Error::other(error.clone()));
        })
    }

    /// Read a file whose own tools accept any bytes: Markdown, C# and MSBuild.
    /// See `docs/architecture.md`.
    pub(crate) fn read_any_encoding(
        sources: Option<&Self>,
        path: &Path,
    ) -> super::SourceReadOutcome {
        match sources {
            Some(store) => store.read_any_encoding_path(path),
            None => one_file_store(path).read_any_encoding_path(path),
        }
    }

    /// Decode a file whose own tools accept any bytes once per store, keeping
    /// the same `Arc<str>` for scoring, tokenizing, and directive lookup.
    pub(crate) fn read_any_encoding_path(&self, path: &Path) -> super::SourceReadOutcome {
        let resolved = if self.inventory.id_for_normalized_path(path).is_some() {
            path.to_path_buf()
        } else {
            super::resolve_path_preserving_symlinks(path)
        };
        let error = match Self::read_prepared_or_open(Some(self), &resolved) {
            Ok(source) => return Ok(source),
            Err(error) => error,
        };
        let Some(invalid) = error
            .get_ref()
            .and_then(|error| error.downcast_ref::<std::string::FromUtf8Error>())
        else {
            return Err(error);
        };
        let slot = super::once_lock_slot(
            self.any_encoding_projections.get_or_init(DashMap::new),
            resolved,
        );
        slot.get_or_init(|| {
            self.increment("source.any_encoding_decodes", 1);
            decode_any(invalid.as_bytes())
        })
        .clone()
        .ok_or(error)
    }

    /// Read text for disable-directive handling, sharing C# UTF-16 decoding with
    /// the C# analyzers instead of falling back to lossy UTF-8.
    pub(crate) fn read_suppression_source_outcome(&self, path: &Path) -> super::SourceReadOutcome {
        if is_csharp_path(path) {
            self.read_any_encoding_path(path)
        } else {
            self.read_source_path(path)
        }
    }

    pub(crate) fn read_suppression_source(&self, path: &Path) -> Option<Arc<str>> {
        self.read_suppression_source_outcome(path).ok()
    }

    /// Parse JSON through a prepared store, or a one-file store when tests omit a session.
    pub fn parse_json_optional(
        sources: Option<&Self>,
        path: &Path,
    ) -> Option<Arc<serde_json::Value>> {
        match sources {
            Some(store) => store.parse_json_path(path).ok(),
            None => one_file_store(path).parse_json_path(path).ok(),
        }
    }
}

/// `None` for a file that names UTF-16 in its byte order mark and is not UTF-16.
fn decode_any(bytes: &[u8]) -> Option<Arc<str>> {
    match decode_by_bom(bytes) {
        Ok(text) => Some(Arc::from(text.as_ref())),
        Err(_) if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) => None,
        Err(_) => Some(Arc::from(String::from_utf8_lossy(bytes).as_ref())),
    }
}

fn one_file_store(path: &Path) -> SourceStore {
    SourceStore::new(Arc::new(FileInventory::from_paths(&[PathBuf::from(path)])))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "optional_tests.rs"]
mod tests;
