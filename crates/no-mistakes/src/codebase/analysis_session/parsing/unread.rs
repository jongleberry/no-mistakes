//! Read one file for a report that goes on when that is impossible.

use crate::codebase::analysis_session::AnalysisSession;
use no_mistakes_ts_facts::unread::Unread;
use oxc_ast::ast::Program;
use std::path::Path;
use std::sync::Arc;

impl AnalysisSession {
    /// What `collect` takes from `file`, or why the file is unread.
    pub(crate) fn read_program<T>(
        &self,
        file: &Path,
        source: &Arc<str>,
        collect: impl for<'a> Fn(&Program<'a>, &str) -> T,
    ) -> Result<T, Unread> {
        self.with_recovered_program_status(file, source, |program, text, error, _| match error {
            Some(error) => Err(Unread::syntax(error)),
            None => Ok(collect(program, text)),
        })
        .unwrap_or_else(|error| Err(Unread::syntax(error.to_string())))
    }
}

/// Why shared facts have nothing for a file, or `None` when they do.
pub(crate) fn failure(parse_error: Option<&str>, operational: Option<&str>) -> Option<Unread> {
    match (operational, parse_error) {
        (Some(error), _) => Some(Unread::source(parse_error.unwrap_or(error))),
        (None, Some(error)) => Some(Unread::syntax(error)),
        (None, None) => None,
    }
}
