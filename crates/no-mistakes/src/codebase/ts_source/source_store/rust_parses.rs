use super::{once_lock_slot, SourceStore};
use crate::codebase::dependencies::graph::rust_test_facts::RustProjection;
use dashmap::DashMap;
use no_mistakes_testing_engine::test_no_skips::{
    parse_rust_file_facts, RustFileFacts, RustModuleLoadError,
};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};

pub(super) type TestSkipSlots =
    DashMap<PathBuf, Arc<OnceLock<Result<Arc<RustFileFacts>, RustModuleLoadError>>>>;

#[derive(Default)]
pub(super) struct RustParses {
    origins: OnceLock<()>,
    no_item_queries: OnceLock<()>,
    count: std::sync::atomic::AtomicUsize,
    pending: dashmap::DashMap<PathBuf, Option<RustProjection>>,
    parse_error_lines: dashmap::DashMap<PathBuf, usize>,
}

impl SourceStore {
    /// Declare before the batch extracts shared language facts, regardless of report order.
    #[doc(hidden)]
    pub fn request_rust_origins(&self) {
        self.rust_parses.origins.get_or_init(|| ());
    }

    /// Only a caller with the complete report list can opt out before extraction.
    /// Open-ended sessions retain items for later reference queries.
    #[doc(hidden)]
    pub fn declare_no_rust_item_queries(&self) {
        self.rust_parses.no_item_queries.get_or_init(|| ());
    }

    pub(crate) fn needs_rust_items(&self) -> bool {
        // A sibling scope sharing these sources can still request origins.
        self.needs_rust_origins() || self.rust_parses.no_item_queries.get().is_none()
    }

    pub(crate) fn needs_rust_origins(&self) -> bool {
        self.rust_parses.origins.get().is_some()
    }

    pub(crate) fn record_origin_traces(&self, count: usize) {
        if count > 0 {
            self.increment("rust.origin_traces", count as u64);
        }
    }

    // The ordinary frontend runs before Cargo ownership. Transfer the owned
    // projection, including parse failures, because syn trees are thread-local.
    pub(crate) fn save_rust_projection(&self, file: &Path, parsed: Option<RustProjection>) {
        self.rust_parses.pending.insert(file.to_owned(), parsed);
    }

    pub(crate) fn take_rust_projection(&self, file: &Path) -> Option<Option<RustProjection>> {
        self.rust_parses
            .pending
            .remove(file)
            .map(|(_, parsed)| parsed)
    }

    #[doc(hidden)]
    pub fn record_rust_parse(&self) {
        self.rust_parses.count.fetch_add(1, Ordering::Relaxed);
        self.increment("rust.syn_parses", 1);
    }

    pub(crate) fn record_rust_parse_error_line(&self, file: &Path, line: usize) {
        self.rust_parses
            .parse_error_lines
            .insert(file.to_owned(), line);
    }

    pub(crate) fn rust_parse_error_line(&self, file: &Path) -> Option<usize> {
        self.rust_parses
            .parse_error_lines
            .get(file)
            .map(|line| *line)
    }

    #[doc(hidden)]
    pub fn rust_parse_count(&self) -> usize {
        self.rust_parses.count.load(Ordering::Relaxed)
    }

    #[doc(hidden)]
    pub fn has_prepared_rust_scans(&self) -> bool {
        self.rust_scans.get().is_some_and(|plan| !plan.is_empty())
    }

    #[doc(hidden)]
    pub fn rust_scan_output(
        &self,
        root: &Path,
        file: &Path,
        key: &crate::config::v2::schema::RuleOptions,
    ) -> Option<(
        Vec<no_mistakes_rule_kernel::finding::RuleFinding>,
        Vec<no_mistakes_rule_kernel::finding::RuleFinding>,
    )> {
        self.rust_scans.get()?.output(root, file, key)
    }

    #[doc(hidden)]
    pub fn rust_test_skip_facts(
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

    #[doc(hidden)]
    pub fn optional_rust_test_skip_facts(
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
