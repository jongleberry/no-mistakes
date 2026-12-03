use crate::codebase::dockerfile_document::DockerfileDocument;
use crate::codebase::ts_source::normalize_discovery_path;
use dashmap::DashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

#[derive(Default)]
pub(super) struct Cache {
    slots: DashMap<PathBuf, Arc<OnceLock<Arc<DockerfileDocument>>>>,
}

impl super::SourceStore {
    pub(crate) fn dockerfile_document(
        &self,
        path: &Path,
        source: Arc<str>,
    ) -> Arc<DockerfileDocument> {
        let cache = self.dockerfiles.get_or_init(Cache::default);
        self.increment("dockerfile.requests", 1);
        super::once_lock_slot(&cache.slots, normalize_discovery_path(path))
            .get_or_init(|| {
                self.increment("dockerfile.parses", 1);
                Arc::new(DockerfileDocument::parse(source))
            })
            .clone()
    }

}
