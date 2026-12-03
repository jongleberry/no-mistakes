use crate::codebase::dockerfile_document::DockerfileDocument;
use crate::codebase::ts_source::normalize_discovery_path;
use dashmap::DashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

#[derive(Default)]
pub(super) struct Cache {
    slots: DashMap<PathBuf, Arc<OnceLock<Arc<DockerfileDocument>>>>,
    #[cfg(test)]
    parse_count: std::sync::atomic::AtomicUsize,
}

impl super::SourceStore {
    pub(crate) fn dockerfile_document(
        &self,
        path: &Path,
        source: Arc<str>,
    ) -> Arc<DockerfileDocument> {
        let cache = self.dockerfiles.get_or_init(Cache::default);
        super::once_lock_slot(&cache.slots, normalize_discovery_path(path))
            .get_or_init(|| {
                #[cfg(test)]
                cache
                    .parse_count
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                Arc::new(DockerfileDocument::parse(source))
            })
            .clone()
    }

    #[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
    pub(crate) fn dockerfile_parse_count(&self) -> usize {
        self.dockerfiles.get().map_or(0, |cache| {
            cache.parse_count.load(std::sync::atomic::Ordering::Relaxed)
        })
    }
}
