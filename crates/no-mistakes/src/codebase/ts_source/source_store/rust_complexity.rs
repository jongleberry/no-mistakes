mod python_metrics;
mod tree_metrics;
use super::{once_lock_slot, SourceStore};
use dashmap::DashMap;
use no_mistakes_metrics::{
    collect_rust_complexity_report_at, native, FunctionComplexity, RustComplexityReport,
};
use std::panic::resume_unwind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::thread;

type RustComplexity = Result<RustComplexityReport, String>;
type Cache<T> = DashMap<(PathBuf, String), Arc<OnceLock<T>>>;

#[derive(Default)]
pub(super) struct Slots {
    rust: Cache<RustComplexity>,
    native: Cache<Result<native::Projections, String>>,
}

impl SourceStore {
    #[doc(hidden)]
    pub fn metric_body_starts(
        &self,
        path: &Path,
        file: &str,
    ) -> Option<std::collections::BTreeMap<String, u32>> {
        let slots = self.rust_complexity.get()?;
        let slot = slots.native.get(&(path.to_owned(), file.to_owned()))?;
        let projection = slot.get()?.as_ref().ok()?;
        Some(projection.body_starts.clone())
    }

    pub(crate) fn native_complexity(
        &self,
        path: &Path,
        source: &str,
        file: &str,
        optional: bool,
    ) -> Result<Vec<FunctionComplexity>, String> {
        let slot = once_lock_slot(
            &self.rust_complexity.get_or_init(Slots::default).native,
            (path.to_path_buf(), file.to_owned()),
        );
        let projections = slot
            .get_or_init(|| match path.extension().and_then(|e| e.to_str()) {
                Some("py") => python_metrics::collect(self, path, source, file),
                Some("go" | "kt" | "kts" | "java" | "rb" | "php") => {
                    tree_metrics::collect(self, path, source, file)
                }
                _ => native::collect(source, file),
            })
            .as_ref()
            .map_err(Clone::clone)?;
        Ok(if optional {
            &projections.optional_chaining
        } else {
            &projections.standard
        }
        .clone())
    }

    #[doc(hidden)]
    pub fn rust_complexity(&self, path: &Path, source: &str, file: &str) -> RustComplexity {
        let slot = once_lock_slot(
            &self.rust_complexity.get_or_init(Slots::default).rust,
            (path.to_path_buf(), file.to_owned()),
        );
        slot.get_or_init(|| {
            // Macro module files are read through this store, never the filesystem.
            // `None` marks the `#[macro_use]` module unknown so calls go through `options.unanalyzable`.
            // ast-grep-ignore: no-discarded-source-read
            let read = |module: &Path| self.read_path(module).ok().map(|text| text.to_string());
            parse_rust_complexity(path, source, file, &read)
        })
        .clone()
    }
}

fn parse_rust_complexity(
    path: &Path,
    source: &str,
    file: &str,
    read: &(dyn Fn(&Path) -> Option<String> + Sync),
) -> RustComplexity {
    // proc-macro2 retains source strings until its thread exits. Keep
    // span storage off persistent workers and return an owned report.
    thread::scope(|scope| {
        let parser = thread::Builder::new()
            .stack_size(no_mistakes_invocation::stack::analysis_stack_size())
            .spawn_scoped(scope, || {
                collect_rust_complexity_report_at(source, file, path, read)
                    .map_err(|error| error.to_string())
            })
            .map_err(|error| format!("could not start Rust complexity parser: {error}"))?;
        match parser.join() {
            Ok(report) => report,
            Err(panic) => resume_unwind(panic),
        }
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
