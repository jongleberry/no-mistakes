use super::{normalize_path, AnalysisSession, Arc, DashMap, Path, PathBuf};
use crate::codebase::ts_source::{javascript_directives, HostDirective};

/// Keyed by path, with the text they were read from: a diff can parse an older
/// revision of the same file.
pub(super) type Cache = DashMap<PathBuf, (Arc<str>, Arc<[HostDirective]>)>;

impl AnalysisSession {
    /// Keeps the directives of a file while its program exists, so the suppression
    /// audit does not parse the file again. `path` is normalized.
    pub(super) fn retain_javascript_directives(
        &self,
        path: &Path,
        source: &Arc<str>,
        program: &oxc_ast::ast::Program<'_>,
    ) {
        if source.contains("no-mistakes-disable-") {
            let found = javascript_directives(source, program).into();
            self.javascript_directives
                .insert(path.to_path_buf(), (Arc::clone(source), found));
        }
    }

    /// `None` when the parser gave up on the file and lost its comments.
    pub(crate) fn javascript_directives(
        &self,
        path: &Path,
        source: &Arc<str>,
    ) -> Option<Arc<[HostDirective]>> {
        let key = normalize_path(path);
        if let Some(known) = self.javascript_directives.get(&key) {
            let (text, found) = known.value();
            if Arc::ptr_eq(text, source) || text == source {
                return Some(Arc::clone(found));
            }
        }
        let found = self
            .with_recovered_program_status(path, source, |program, source, _, panicked| {
                (!panicked).then(|| javascript_directives(source, program).into())
            })
            .ok()
            .flatten();
        // Only this lookup needed the program, so do not hold it for the request.
        crate::ast::evict_request_parse_cache_path(path);
        found
    }
}
