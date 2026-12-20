use super::{once_lock_slot, SourceStore};
use dashmap::DashMap;
use no_mistakes_rules_testing::test_no_skips::{
    parse_rust_file_facts, RustFileFacts, RustModuleLoadError,
};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};

pub(super) type TestSkipSlots =
    DashMap<PathBuf, Arc<OnceLock<Result<Arc<RustFileFacts>, RustModuleLoadError>>>>;

impl SourceStore {
    pub(crate) fn record_rust_parse(&self) {
        self.rust_parse_count.fetch_add(1, Ordering::Relaxed);
        self.increment("rust.syn_parses", 1);
    }

    #[doc(hidden)]
    pub fn rust_parse_count(&self) -> usize {
        self.rust_parse_count.load(Ordering::Relaxed)
    }

    #[doc(hidden)]
    pub fn has_prepared_rust_scans(&self) -> bool {
        self.rust_scans.get().is_some_and(|plan| !plan.is_empty())
    }

    pub(crate) fn rust_test_skip_facts(
        &self,
        path: &Path,
    ) -> Result<Arc<RustFileFacts>, RustModuleLoadError> {
        let normalized = crate::codebase::ts_resolver::normalize_path(path);
        let slot = once_lock_slot(
            self.rust_test_skips.get_or_init(DashMap::new),
            normalized.clone(),
        );
        slot.get_or_init(|| {
            let source = self
                .read_path(&normalized)
                .map_err(|err| RustModuleLoadError::Read(err.to_string()))?;
            self.record_rust_parse();
            parse_rust_file_facts(&source)
                .map(Arc::new)
                .map_err(RustModuleLoadError::Parse)
        })
        .clone()
    }

    pub(crate) fn optional_rust_test_skip_facts(
        &self,
        path: &Path,
    ) -> Option<Result<Arc<RustFileFacts>, RustModuleLoadError>> {
        let normalized = crate::codebase::ts_resolver::normalize_path(path);
        let source = match self.read_path(&normalized) {
            Ok(text) => text,
            Err(err)
                if matches!(
                    err.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                ) =>
            {
                return None;
            }
            Err(err) => return Some(Err(RustModuleLoadError::Read(err.to_string()))),
        };
        let slot = once_lock_slot(self.rust_test_skips.get_or_init(DashMap::new), normalized);
        Some(
            slot.get_or_init(|| {
                self.record_rust_parse();
                parse_rust_file_facts(&source)
                    .map(Arc::new)
                    .map_err(RustModuleLoadError::Parse)
            })
            .clone(),
        )
    }
}
