use super::SourceStore;
use std::sync::atomic::Ordering;

use crate::codebase::dependencies::graph::rust_test_facts::RustProjection;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct RustParses {
    count: std::sync::atomic::AtomicUsize,
    pending: dashmap::DashMap<PathBuf, Option<RustProjection>>,
}

impl SourceStore {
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

    pub(crate) fn record_rust_parse(&self) {
        self.rust_parses.count.fetch_add(1, Ordering::Relaxed);
        self.increment("rust.syn_parses", 1);
    }

    #[doc(hidden)]
    pub fn rust_parse_count(&self) -> usize {
        self.rust_parses.count.load(Ordering::Relaxed)
    }

    #[doc(hidden)]
    pub fn has_prepared_rust_scans(&self) -> bool {
        self.rust_scans.get().is_some_and(|plan| !plan.is_empty())
    }
}
