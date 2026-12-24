//! Reports that go on without a file they could not read, and name it.

use crate::syntax_helpers::format_parse_diagnostic;
use oxc_allocator::Allocator;
use oxc_ast::ast::Program;
use oxc_span::SourceType;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Why nothing is known about a file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Unread {
    reason: &'static str,
    message: String,
}

/// An unread file as a report names it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct IncompleteFile {
    pub file: String,
    pub reason: String,
    pub message: String,
}

impl IncompleteFile {
    /// The file and the reason, for a message on stderr or in an error.
    pub fn line(&self) -> String {
        format!("{}: {}", self.file, self.message)
    }
}

impl Unread {
    /// The file could not be opened or read.
    pub fn source(message: impl Into<String>) -> Self {
        Self {
            reason: "operational-error",
            message: message.into(),
        }
    }

    /// The file was read, but does not parse.
    pub fn syntax(message: impl Into<String>) -> Self {
        Self {
            reason: "parse-error",
            message: message.into(),
        }
    }

    pub fn is_syntax(&self) -> bool {
        self.reason == "parse-error"
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    /// `file` is the path the report shows.
    pub fn at(&self, file: String) -> IncompleteFile {
        IncompleteFile {
            file,
            reason: self.reason.to_string(),
            message: self.message.clone(),
        }
    }
}

/// Whether the shared parser rejects JSX in `file`, although JSX is common there:
/// `.js`, `.mjs` and `.cjs`.
pub fn may_hide_jsx(file: &Path) -> bool {
    SourceType::from_path(file).is_ok_and(|kind| kind.is_javascript() && !kind.is_jsx())
}

/// Parse a file that failed once more, now with JSX. `error` is what the first
/// parse said, and stays the answer for a file that cannot hide JSX.
pub fn parse_with_jsx<T>(
    file: &Path,
    source: &str,
    error: String,
    collect: impl for<'a> FnOnce(&Program<'a>, &str) -> T,
) -> Result<T, Unread> {
    if !may_hide_jsx(file) {
        return Err(Unread::syntax(error));
    }
    let source_type = SourceType::from_path(file).unwrap_or_default();
    let allocator = Allocator::default();
    let parsed = crate::ast::parse(file, &allocator, source, source_type.with_jsx(true));
    if parsed.fatal_error || !parsed.diagnostics.is_empty() {
        let message = format_parse_diagnostic(file, &parsed.diagnostics);
        return Err(Unread::syntax(message));
    }
    Ok(collect(&parsed.program, source))
}
