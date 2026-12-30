use super::{SourceReadOutcome, SourceStore};
use dashmap::DashMap;
pub(crate) use no_mistakes_rule_kernel::paths::resolve_path_preserving_symlinks;
use std::hash::Hash;
use std::io;
use std::path::Path;
use std::sync::{Arc, OnceLock};

/// Retain invalid bytes in the memoized failure for strict consumers.
fn read_utf8_arc(store: &SourceStore, path: &Path) -> io::Result<Arc<str>> {
    let bytes = store.read_bytes(path)?;
    let string = String::from_utf8(bytes)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    Ok(Arc::from(string))
}

impl SourceStore {
    pub(super) fn increment(&self, metric: &'static str, amount: u64) {
        if let Some(observer) = &self.observer {
            observer.increment(metric, amount);
        }
    }
    pub(super) fn read_utf8_observed(&self, path: &Path) -> io::Result<Arc<str>> {
        match &self.observer {
            Some(observer) => observer.trace_source_read(|| read_utf8_arc(self, path)),
            None => read_utf8_arc(self, path),
        }
    }

    /// Decode language source lossily from the same memoized physical read.
    #[doc(hidden)]
    pub fn read_source_path(&self, path: &Path) -> SourceReadOutcome {
        let resolved = if self.inventory.id_for_normalized_path(path).is_some() {
            path.to_path_buf()
        } else {
            resolve_path_preserving_symlinks(path)
        };
        let error = match self.read_path(&resolved) {
            Ok(source) => return Ok(source),
            Err(error) => error,
        };
        let Some(invalid) = error
            .get_ref()
            .and_then(|error| error.downcast_ref::<std::string::FromUtf8Error>())
        else {
            return Err(error);
        };
        let slot = once_lock_slot(&self.source_projections, resolved);
        slot.get_or_init(|| {
            Ok(Arc::from(
                String::from_utf8_lossy(invalid.as_bytes()).as_ref(),
            ))
        })
        .clone()
    }
}

pub(super) fn once_lock_slot<K, T>(map: &DashMap<K, Arc<OnceLock<T>>>, key: K) -> Arc<OnceLock<T>>
where
    K: Eq + Hash,
{
    if let Some(existing) = map.get(&key) {
        return Arc::clone(existing.value());
    }
    Arc::clone(
        map.entry(key)
            .or_insert_with(|| Arc::new(OnceLock::new()))
            .value(),
    )
}

impl no_mistakes_rule_kernel::source_access::RuleSources for SourceStore {
    fn read_path(&self, path: &Path) -> SourceReadOutcome {
        self.read_path(path)
    }

    fn read_source_path(&self, path: &Path) -> SourceReadOutcome {
        self.read_source_path(path)
    }

    fn key_line(
        &self,
        path: &Path,
        key: &no_mistakes_rule_kernel::validate_options::ConfigPath,
    ) -> Option<usize> {
        self.config_locations(path)?.line(key)
    }
}

impl no_mistakes_ts_analysis::source_access::SourceAccess for SourceStore {
    fn read_path(&self, path: &Path) -> SourceReadOutcome {
        SourceStore::read_path(self, path)
    }

    fn read_source_path(&self, path: &Path) -> SourceReadOutcome {
        SourceStore::read_source_path(self, path)
    }

    fn parse_json_path(&self, path: &Path) -> super::JsonParseOutcome {
        SourceStore::parse_json_path(self, path)
    }

    fn contains_visible_path(&self, path: &Path) -> Option<bool> {
        Some(
            self.inventory
                .classification_for_path(path)
                .is_some_and(super::super::FileClassification::target_is_file),
        )
    }

    fn has_directory_links(&self) -> bool {
        self.plan_links
            .get()
            .is_some_and(|links| links.has_directory_links())
    }

    fn project_linked_path(&self, path: &Path) -> Option<std::path::PathBuf> {
        self.plan_links.get()?.project(path)
    }

    fn project_linked_walk(
        &self,
        path: &Path,
    ) -> (Vec<std::path::PathBuf>, Vec<std::path::PathBuf>) {
        let Some(links) = self.plan_links.get() else {
            return (Vec::new(), Vec::new());
        };
        let mut followed = Vec::new();
        let targets = links.project_walk(path, false, |link| followed.push(link.to_owned()));
        (targets, followed)
    }

    fn linked_visible_aliases(
        &self,
    ) -> &[no_mistakes_ts_analysis::source_access::LinkedDirectoryAlias] {
        SourceStore::linked_visible_aliases(self)
    }
}

impl super::SourceStore {
    #[doc(hidden)]
    pub fn linked_visible_aliases(
        &self,
    ) -> &[no_mistakes_ts_analysis::source_access::LinkedDirectoryAlias] {
        let Some(links) = self
            .plan_links
            .get()
            .filter(|links| links.has_directory_links())
        else {
            return &[];
        };
        self.linked_visible_aliases
            .get_or_init(|| {
                self.linked_alias_index_builds
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                links.collect_visible_aliases(&self.inventory.paths(), || {
                    self.linked_alias_resolutions
                        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                })
            })
            .as_slice()
    }

    #[doc(hidden)]
    pub fn linked_alias_index_build_count(&self) -> usize {
        self.linked_alias_index_builds
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    #[doc(hidden)]
    pub fn linked_alias_resolution_count(&self) -> usize {
        self.linked_alias_resolutions
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    #[doc(hidden)]
    pub fn physical_read_count(&self) -> usize {
        self.physical_reads
            .load(std::sync::atomic::Ordering::Relaxed)
    }
    pub(super) fn record_source_read(&self, path: &Path) {
        self.physical_reads
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.increment("source.reads", 1);
        if let Some(observer) = &self.observer {
            observer.record_source_read(path);
        }
    }
}
