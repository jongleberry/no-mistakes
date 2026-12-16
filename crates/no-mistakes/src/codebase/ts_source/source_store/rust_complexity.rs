use super::{once_lock_slot, SourceStore};
use dashmap::DashMap;
use no_mistakes_metrics::{collect_rust_complexity_report_at, RustComplexityReport};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

type RustComplexity = Result<RustComplexityReport, String>;
pub(super) type Slots = DashMap<(PathBuf, String), Arc<OnceLock<RustComplexity>>>;

impl SourceStore {
    pub(crate) fn rust_complexity(&self, path: &Path, source: &str, file: &str) -> RustComplexity {
        let slot = once_lock_slot(
            self.rust_complexity.get_or_init(DashMap::new),
            (path.to_path_buf(), file.to_owned()),
        );
        slot.get_or_init(|| {
            collect_rust_complexity_report_at(source, file, Some(path))
                .map_err(|error| error.to_string())
        })
        .clone()
    }
}
