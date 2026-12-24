use super::MigrationHistory;
use no_mistakes_postgres_sql::SqlSchemaFileFacts;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// Replayed migrations of one check, by the files they read, so that rules share a replay.
#[derive(Default)]
pub struct HistoryCache(Mutex<BTreeMap<Vec<PathBuf>, Arc<MigrationHistory>>>);

impl HistoryCache {
    /// Replays outside the lock: two rules may do the same work once, but never wait in a lock.
    pub(crate) fn replay(
        &self,
        root: &Path,
        files: &[&SqlSchemaFileFacts],
    ) -> Arc<MigrationHistory> {
        let key: Vec<_> = files.iter().map(|file| file.path.clone()).collect();
        let entries = || self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let known = entries().get(&key).cloned();
        known.unwrap_or_else(|| {
            let history = Arc::new(MigrationHistory::replay(root, files));
            entries().insert(key, history.clone());
            history
        })
    }
}
