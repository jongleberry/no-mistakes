//! Read one file for a report that goes on when that is impossible.

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_resolver::normalize_path;
use dashmap::DashMap;
use no_mistakes_ts_facts::unread::Unread;
use oxc_ast::ast::Program;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

/// The prop types of targets that do not parse, by file.
pub(in crate::codebase::analysis_session) type RecoveredPropTypes =
    DashMap<PathBuf, Arc<OnceLock<Option<Vec<String>>>>>;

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

    /// What `read` gives for `file`. It runs once, however many reports of a
    /// request ask for the prop types of that target.
    pub(crate) fn recovered_prop_types(
        &self,
        file: &Path,
        read: impl FnOnce() -> Option<Vec<String>>,
    ) -> Option<Vec<String>> {
        let key = normalize_path(file);
        // The map is unlocked again before the file is parsed.
        let kept = Arc::clone(&self.recovered_prop_types.entry(key).or_default());
        kept.get_or_init(read).clone()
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
