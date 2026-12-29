use super::SourceStore;
use crate::codebase::ts_source::FileInventory;
use no_mistakes_lockfile::keyed_diff::decode_by_bom;
use std::path::{Path, PathBuf};
use std::sync::Arc;

impl SourceStore {
    /// Read through a prepared store, or a one-file store when tests omit a session.
    pub(crate) fn read_prepared_or_open(
        sources: Option<&Self>,
        path: &Path,
    ) -> super::SourceReadOutcome {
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
        let error = match Self::read_prepared_or_open(sources, path) {
            Ok(source) => return Ok(source),
            Err(error) => error,
        };
        error
            .get_ref()
            .and_then(|error| error.downcast_ref::<std::string::FromUtf8Error>())
            .and_then(|invalid| decode_any(invalid.as_bytes()))
            .ok_or(error)
    }

    /// Parse JSON through a prepared store, or a one-file store when tests omit a session.
    pub(crate) fn parse_json_optional(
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
