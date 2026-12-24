//! Read one file for a report that goes on when that is impossible.

use crate::codebase::analysis_session::AnalysisSession;
use no_mistakes_ts_facts::unread::{may_hide_jsx, parse_with_jsx, Unread};
use oxc_ast::ast::Program;
use std::path::Path;
use std::sync::Arc;

impl AnalysisSession {
    /// What `collect` takes from `file`, or why the file is unread. A `.js`,
    /// `.mjs` or `.cjs` file that fails is parsed once more with JSX.
    pub(crate) fn read_program<T>(
        &self,
        file: &Path,
        source: &Arc<str>,
        collect: impl for<'a> Fn(&Program<'a>, &str) -> T,
    ) -> Result<T, Unread> {
        let parsed =
            self.with_recovered_program_status(
                file,
                source,
                |program, text, error, _| match error {
                    Some(error) => Err(error),
                    None => Ok(collect(program, text)),
                },
            );
        match parsed {
            Ok(Ok(collected)) => Ok(collected),
            Ok(Err(error)) => parse_with_jsx(file, source, error, collect),
            Err(error) => Err(Unread::syntax(error.to_string())),
        }
    }

    /// The same answer for a file that already failed in the shared facts of a
    /// batched request. `failure` is what those facts say.
    pub(crate) fn reread_program<T>(
        &self,
        file: &Path,
        failure: &Unread,
        collect: impl for<'a> Fn(&Program<'a>, &str) -> T,
    ) -> Result<T, Unread> {
        if !failure.is_syntax() || !may_hide_jsx(file) {
            return Err(failure.clone());
        }
        let source = self
            .read_source(file)
            .map_err(|error| Unread::source(error.to_string()))?;
        parse_with_jsx(file, &source, failure.message().to_string(), collect)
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
