use super::{
    Allocator, Arc, CachedProgram, ParseMode, ParsedProgram, Path, ProgramOwner, SourceType,
};
use anyhow::Context;

/// OXC's `new_target_outside_function` diagnostic carries no structured code, so
/// the sibling test pins this exact text against parser upgrades.
const UNEXPECTED_NEW_TARGET_DIAGNOSTIC: &str = "Unexpected new.target expression";

/// Whether the regular file-backed parser uses exactly the legacy
/// `extract_symbols_at_path` source type for `path`.
pub fn legacy_symbols_share_standard_parse(path: &Path) -> bool {
    let Ok(source_type) = SourceType::from_path(path) else {
        return false;
    };
    !source_type.is_javascript()
        && !source_type.is_typescript_definition()
        && source_type.is_unambiguous()
}

impl ParseMode {
    pub(super) fn for_path(self, path: &Path) -> Self {
        if self == Self::Standard && crate::ast::package_mode::allows_top_level_return(path) {
            Self::WithTopLevelReturn
        } else {
            self
        }
    }
}

pub(super) fn parse_program(
    path: &Path,
    source: Arc<str>,
    mode: ParseMode,
) -> Result<CachedProgram, String> {
    let source_type = source_type(path, mode)
        .with_context(|| format!("unsupported JavaScript/TypeScript file: {}", path.display()))
        .map_err(|error| error.to_string())?;
    let owner = ProgramOwner {
        allocator: Allocator::default(),
        source,
        source_type,
    };
    CachedProgram::try_new(owner, |owner| {
        let parsed = parse_with_source_type(path, owner, mode);
        let strict_error = if parsed.fatal_error || !parsed.diagnostics.is_empty() {
            Some(
                parsed
                    .diagnostics
                    .first()
                    .map(|error| format!("{error:?}"))
                    .unwrap_or("unknown error (parser panicked)".to_string()),
            )
        } else {
            None
        };
        let diagnostic_error = (parsed.fatal_error || !parsed.diagnostics.is_empty())
            .then(|| crate::syntax_helpers::format_parse_diagnostic(path, &parsed.diagnostics));
        let panic_error = parsed.fatal_error.then(|| {
            let detail = parsed
                .diagnostics
                .first()
                .map(|error| format!("{error:?}"))
                .unwrap_or("unknown error (parser panicked)".to_string());
            format!("failed to parse TypeScript source: {detail}")
        });
        let diagnostic_offset = parsed
            .diagnostics
            .first()
            .and_then(|error| error.labels.iter().next())
            .map(|label| label.offset() as usize);
        Ok(ParsedProgram {
            diagnostic_offset,
            program: parsed.program,
            tokens: crate::ast::token_demand::requested(path).then_some(parsed.tokens),
            strict_error,
            diagnostic_error,
            panic_error,
        })
    })
}

fn parse_with_source_type<'a>(
    path: &Path,
    owner: &'a ProgramOwner,
    mode: ParseMode,
) -> crate::ast::ParserReturn<'a> {
    if mode == ParseMode::LegacySymbols {
        return crate::ast::parse_symbols(path, &owner.allocator, &owner.source, owner.source_type);
    }
    let parse = |source_type| crate::ast::parse(path, &owner.allocator, &owner.source, source_type);
    let parsed = parse(owner.source_type);
    // Inference preserves static imports for runner-transpiled .js files.
    // OXC only enables wrapper new.target syntax with a CommonJS source type.
    if mode == ParseMode::WithTopLevelReturn
        && parsed.program.source_type.is_script()
        && !parsed.fatal_error
        && !parsed.diagnostics.is_empty()
        && parsed
            .diagnostics
            .iter()
            .all(|error| error.message == UNEXPECTED_NEW_TARGET_DIAGNOSTIC)
    {
        return parse(owner.source_type.with_commonjs(true));
    }
    parsed
}

fn source_type(path: &Path, mode: ParseMode) -> anyhow::Result<SourceType> {
    match mode {
        ParseMode::Standard | ParseMode::WithTopLevelReturn => {
            crate::ast::source_type(path).map_err(Into::into)
        }
        ParseMode::TypeScriptFallback => crate::ast::source_type(path).or(Ok(SourceType::ts())),
        ParseMode::LegacySymbols => {
            let is_tsx = matches!(
                path.extension().and_then(|extension| extension.to_str()),
                Some("tsx" | "jsx")
            );
            Ok(if is_tsx {
                SourceType::tsx()
            } else {
                SourceType::ts()
            })
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "parse_tests.rs"]
mod tests;
