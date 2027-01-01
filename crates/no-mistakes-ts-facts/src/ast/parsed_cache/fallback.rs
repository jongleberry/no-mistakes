use super::{Arc, ParseMode, ParsedProgramCache, Path, Program};

impl ParsedProgramCache {
    pub fn with_recovered_typescript_program_observed<T>(
        &self,
        path: &Path,
        source: Arc<str>,
        on_parse: impl FnOnce(),
        analyze: impl for<'a> FnOnce(&'a Program<'a>, &'a str, Option<String>) -> T,
    ) -> Result<T, String> {
        let cached = self.cached_program(path, source, ParseMode::TypeScriptFallback, on_parse)?;
        Ok(cached.with_dependent(|owner, parsed| {
            analyze(
                &parsed.program,
                owner.source.as_ref(),
                parsed.syntax_error.clone(),
            )
        }))
    }

    pub fn with_recovered_component_program_observed<T>(
        &self,
        path: &Path,
        source: Arc<str>,
        jsx: bool,
        allow_return: bool,
        on_parse: impl FnOnce(),
        analyze: impl for<'a> FnOnce(&'a Program<'a>, &'a str, Option<String>) -> T,
    ) -> Result<T, String> {
        let mode = ParseMode::Component { jsx, allow_return };
        let cached = self.cached_program(path, source, mode, on_parse)?;
        Ok(cached.with_dependent(|owner, parsed| {
            analyze(
                &parsed.program,
                owner.source.as_ref(),
                parsed.syntax_error.clone(),
            )
        }))
    }
}
