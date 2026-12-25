//! Read one file for a report that goes on when that is impossible.

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_resolver::normalize_path;
use dashmap::DashMap;
use no_mistakes_ts_facts::unread::{may_hide_jsx, parse_with_jsx, Unread};
use oxc_ast::ast::Program;
use std::any::{Any, TypeId};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

/// What second parses gave, by file, root, type of result and settings. Many
/// reports of one request ask for the same file.
pub(in crate::codebase::analysis_session) type JsxReads =
    DashMap<(PathBuf, PathBuf, TypeId, String), Arc<OnceLock<Box<dyn Any + Send + Sync>>>>;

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
            Ok(Err(error)) => self.parse_with_jsx(file, source, error, collect),
            Err(error) => Err(Unread::syntax(error.to_string())),
        }
    }

    /// The same answer for a file that already failed in the shared facts of a
    /// batched request. `failure` is what those facts say.
    ///
    /// The session keeps the answer for each `file`, `root` and `T`, so the
    /// reports of a request share it. `collect` may depend on nothing else, and
    /// each kind of facts needs a type of its own.
    pub(crate) fn reread_program<T: Clone + Send + Sync + 'static>(
        &self,
        root: &Path,
        file: &Path,
        failure: &Unread,
        collect: impl for<'a> Fn(&Program<'a>, &str) -> T,
    ) -> Result<T, Unread> {
        self.reread_program_with(root, file, failure, "", collect)
    }

    /// [`Self::reread_program`] for a `collect` that depends on the configuration.
    /// `settings` holds all of it that `collect` uses: the reports of a request can
    /// name different configurations, and only equal `settings` share an answer.
    pub(crate) fn reread_program_with<T: Clone + Send + Sync + 'static>(
        &self,
        root: &Path,
        file: &Path,
        failure: &Unread,
        settings: &str,
        collect: impl for<'a> Fn(&Program<'a>, &str) -> T,
    ) -> Result<T, Unread> {
        if !failure.is_syntax() || !may_hide_jsx(file) {
            return Err(failure.clone());
        }
        self.keep_read_with(root, file, settings, || {
            self.read_source(file)
                .map_err(|error| Unread::source(error.to_string()))
                .and_then(|source| {
                    self.parse_with_jsx(file, &source, failure.message().to_string(), collect)
                })
        })
        .unwrap_or_else(|| Err(failure.clone()))
    }

    /// What `read` gives for `file`. It runs once for each `file`, `root` and
    /// `T`, however many reports of a request ask.
    pub(crate) fn keep_read<T: Clone + Send + Sync + 'static>(
        &self,
        root: &Path,
        file: &Path,
        read: impl FnOnce() -> T,
    ) -> Option<T> {
        self.keep_read_with(root, file, "", read)
    }

    fn keep_read_with<T: Clone + Send + Sync + 'static>(
        &self,
        root: &Path,
        file: &Path,
        settings: &str,
        read: impl FnOnce() -> T,
    ) -> Option<T> {
        let key = (
            normalize_path(file),
            root.to_path_buf(),
            TypeId::of::<T>(),
            settings.to_string(),
        );
        // The map is unlocked again before the file is parsed.
        let kept = Arc::clone(&self.jsx_reads.entry(key).or_default());
        let kept = kept.get_or_init(|| Box::new(read()));
        kept.downcast_ref::<T>().cloned()
    }

    fn parse_with_jsx<T>(
        &self,
        file: &Path,
        source: &Arc<str>,
        error: String,
        collect: impl for<'a> Fn(&Program<'a>, &str) -> T,
    ) -> Result<T, Unread> {
        if !may_hide_jsx(file) {
            return Err(Unread::syntax(error));
        }
        // A CommonJS package allows a `return` outside a function here too.
        self.with_package_mode(file, source, || {
            self.record_parse(file);
            parse_with_jsx(file, source, collect)
        })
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
