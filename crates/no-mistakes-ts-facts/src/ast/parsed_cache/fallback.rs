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
                parsed.diagnostic_error.clone(),
            )
        }))
    }
}
