use super::{normalize_path, AnalysisSession, Arc, Path};
use std::cell::Cell;

impl AnalysisSession {
    /// Parse projected component scripts with explicit JSX and top-level
    /// return options while retaining recovered diagnostics.
    pub fn with_recovered_component_program<T>(
        &self,
        path: &Path,
        source: &Arc<str>,
        jsx: bool,
        allow_return: bool,
        analyze: impl for<'a> FnOnce(&'a oxc_ast::ast::Program<'a>, &'a str, Option<String>) -> T,
    ) -> anyhow::Result<T> {
        let path = normalize_path(path);
        self.increment("parse.requests", 1);
        let parse_started = Cell::new(false);
        let result = crate::ast::with_recovered_component_program_observed(
            &path,
            Arc::clone(source),
            jsx,
            allow_return,
            || {
                parse_started.set(true);
                self.record_parse(&path);
            },
            |program, source, parse_error| {
                self.record_parse_error_if(parse_started.get(), parse_error.is_some());
                analyze(program, source, parse_error)
            },
        );
        self.record_parse_error_if(parse_started.get(), result.is_err());
        result
    }
}
