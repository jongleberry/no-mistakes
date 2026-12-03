use crate::codebase::yaml_document::Document;
use dashmap::DashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

pub(super) type Slots = DashMap<PathBuf, Arc<OnceLock<Arc<PositionalYaml>>>>;

pub(crate) struct PositionalYaml {
    pub(crate) document: Document,
    pub(crate) incomplete_line: Option<usize>,
    pub(crate) recovery: Option<Document>,
}

impl super::SourceStore {
    pub(crate) fn positional_yaml(&self, path: &Path, source: &str) -> Arc<PositionalYaml> {
        let path = crate::codebase::ts_source::normalize_discovery_path(path);
        let slots = self.positional_yaml.get_or_init(DashMap::new);
        super::once_lock_slot(slots, path)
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
