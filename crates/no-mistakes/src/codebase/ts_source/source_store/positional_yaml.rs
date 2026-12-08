use super::{once_lock_slot, SourceStore};
use crate::codebase::ts_source::normalize_discovery_path;
use crate::codebase::yaml_document::{Document, SingleDocumentError};
use dashmap::DashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

type Outcome = Result<Arc<Document>, SingleDocumentError>;

#[derive(Default)]
pub(super) struct Slots {
    documents: DashMap<PathBuf, Arc<OnceLock<Outcome>>>,
    images: DashMap<PathBuf, Arc<OnceLock<Arc<PositionalYaml>>>>,
}

pub(crate) struct PositionalYaml {
    pub(crate) document: Document,
    pub(crate) incomplete_line: Option<usize>,
    pub(crate) recovery: Option<Document>,
}

impl SourceStore {
    pub(crate) fn parse_loaded_positional_yaml(&self, path: &Path, source: &str) -> Outcome {
        let slots = self.positional_yaml.get_or_init(Slots::default);
        let slot = once_lock_slot(&slots.documents, normalize_discovery_path(path));
        self.increment("yaml.requests", 1);
        let initialized = std::cell::Cell::new(false);
        let result = slot.get_or_init(|| {
            initialized.set(true);
            self.yaml_parse_count
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            self.increment("yaml.parses", 1);
            self.increment("yaml.positional_parses", 1);
            let result = Document::parse_single_with_scalars(source.trim_start_matches('\u{feff}'));
            if result.is_err() {
                self.increment("yaml.errors", 1);
            }
            result.map(Arc::new)
        });
        if !initialized.get() {
            self.increment("yaml.cache_hits", 1);
        }
        result.clone()
    }

    pub(crate) fn positional_yaml(&self, path: &Path, source: &str) -> Arc<PositionalYaml> {
        let path = normalize_discovery_path(path);
        let slots = self.positional_yaml.get_or_init(Slots::default);
        once_lock_slot(&slots.images, path)
            .get_or_init(|| {
                let (document, incomplete_line) = Document::parse_with_comments(source);
                let recovery = incomplete_line.and_then(|_| Document::parse_with_scalars(source));
                Arc::new(PositionalYaml {
                    document,
                    incomplete_line,
                    recovery,
                })
            })
            .clone()
    }
}
