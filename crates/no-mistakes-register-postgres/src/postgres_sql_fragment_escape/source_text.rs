use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_core::codebase::ts_source::SourceStore;
use std::path::Path;
use std::sync::Arc;

pub(super) fn file_text(
    ts: &TsFileFacts,
    sources: Option<&SourceStore>,
    file: &Path,
) -> Option<Arc<str>> {
    ts.source.clone().or_else(|| {
        // `scan_file` reports a file that cannot be read.
        // ast-grep-ignore: no-discarded-source-read
        SourceStore::read_prepared_or_open(sources, file).ok()
    })
}
