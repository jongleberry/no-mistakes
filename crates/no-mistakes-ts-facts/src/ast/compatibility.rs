use super::{current_request_parse_cache, Arc, Path, Program, Result};

/// Parse recovered source with an explicit TypeScript fallback for unknown
/// extensions. `on_parse` has the same physical-work semantics as above.
pub fn with_recovered_typescript_program_observed<T>(
    path: &Path,
    source: Arc<str>,
    on_parse: impl FnOnce(),
    analyze: impl for<'a> FnOnce(&'a Program<'a>, &'a str, Option<String>) -> T,
) -> Result<T> {
    let cache = current_request_parse_cache().unwrap_or_default();
    cache
        .with_recovered_typescript_program_observed(path, source, on_parse, analyze)
        .map_err(|error| anyhow::anyhow!(crate::syntax_error::located(path.display(), &error)))
}

/// Parse projected component script text with explicit JSX and top-level
/// return settings while retaining recovered diagnostics.
pub fn with_recovered_component_program_observed<T>(
    path: &Path,
    source: Arc<str>,
    jsx: bool,
    allow_return: bool,
    on_parse: impl FnOnce(),
    analyze: impl for<'a> FnOnce(&'a Program<'a>, &'a str, Option<String>) -> T,
) -> Result<T> {
    let cache = current_request_parse_cache().unwrap_or_default();
    cache
        .with_recovered_component_program_observed(
            path,
            source,
            jsx,
            allow_return,
            on_parse,
            analyze,
        )
        .map_err(|error| anyhow::anyhow!(crate::syntax_error::located(path.display(), &error)))
}

/// Parse with the historical symbols source type: TypeScript for every file
/// except `.tsx` and `.jsx`, which use TSX. `.js`, `.mjs` and `.cjs` files are
/// read with JSX first, and as plain TypeScript when that fails. Recovered
/// diagnostics remain available to the caller; only a parser panic is fatal.
pub fn with_legacy_symbols_program_observed<T>(
    path: &Path,
    source: Arc<str>,
    on_parse: impl FnOnce(),
    analyze: impl for<'a> FnOnce(&'a Program<'a>, &'a str, Option<String>) -> T,
) -> Result<T> {
    let cache = current_request_parse_cache().unwrap_or_default();
    cache
        .with_legacy_symbols_program_observed(path, source, on_parse, analyze)
        .map_err(|error| anyhow::anyhow!(crate::syntax_error::located(path.display(), &error)))
}
