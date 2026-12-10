use super::*;
use anyhow::Context;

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
        if self == Self::Standard && crate::ast::package_mode::is_commonjs(path) {
            Self::CommonJs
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
        let parsed = crate::ast::parse(path, &owner.allocator, &owner.source, owner.source_type);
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
        Ok(ParsedProgram {
            program: parsed.program,
            tokens: crate::ast::token_demand::requested(path).then_some(parsed.tokens),
            strict_error,
            diagnostic_error,
            panic_error,
        })
    })
}

fn source_type(path: &Path, mode: ParseMode) -> anyhow::Result<SourceType> {
    match mode {
        ParseMode::Standard => SourceType::from_path(path).map_err(Into::into),
        ParseMode::CommonJs => Ok(SourceType::from_path(path)?.with_commonjs(true)),
        ParseMode::TypeScriptFallback => SourceType::from_path(path).or(Ok(SourceType::ts())),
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
