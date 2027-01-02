use no_mistakes_ts_facts::unread::IncompleteFile;

/// Name the files a report could not use on stderr. `consequence` says what the
/// report misses because of one of them. `missing-facts` entries print their
/// own message without `consequence`.
pub fn warn_incomplete_files(files: &[IncompleteFile], consequence: &str) {
    for unread in files {
        if unread.reason == "missing-facts" {
            crate::diagnostics::print_stderr(format_args!("warning: {}", unread.line()));
            continue;
        }
        let (place, reason) = unread.place();
        if unread.reason == "missing-facts" {
            crate::diagnostics::print_stderr(format_args!("warning: {place}: {reason}"));
            continue;
        }
        crate::diagnostics::print_stderr(format_args!(
            "warning: {place}: this file could not be read, so {consequence}: {reason}"
        ));
    }
}
