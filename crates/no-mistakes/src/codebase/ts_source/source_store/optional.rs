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

    /// Read through a prepared store, or a one-file store when tests omit a session.
    pub(crate) fn read_optional(sources: Option<&Self>, path: &Path) -> Option<Arc<str>> {
        Self::read_prepared_or_open(sources, path).ok()
    }

    /// Read an MSBuild project or imported file, decoding UTF-16 by its byte
    /// order mark. A file that cannot be decoded keeps the UTF-8 read error.
    pub(crate) fn read_msbuild(sources: Option<&Self>, path: &Path) -> super::SourceReadOutcome {
        let error = match Self::read_prepared_or_open(sources, path) {
            Ok(source) => return Ok(source),
            Err(error) => error,
        };
        error
            .get_ref()
            .and_then(|error| error.downcast_ref::<std::string::FromUtf8Error>())
            .and_then(|invalid| decode_by_bom(invalid.as_bytes()).ok())
            .map(|source| Arc::from(source.as_ref()))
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

fn one_file_store(path: &Path) -> SourceStore {
    SourceStore::new(Arc::new(FileInventory::from_paths(&[PathBuf::from(path)])))
}
