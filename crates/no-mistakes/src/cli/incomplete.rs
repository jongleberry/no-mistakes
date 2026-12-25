use no_mistakes_ts_facts::unread::IncompleteFile;

/// Name the files a report could not use on stderr. `consequence` says what the
/// report misses because of one of them.
pub fn warn_incomplete_files(files: &[IncompleteFile], consequence: &str) {
    for unread in files {
        crate::diagnostics::print_stderr(format_args!(
            "warning: {}: this file could not be read, so {consequence}: {}",
            unread.file, unread.message
        ));
    }
}
