//! Reports that go on without a file they could not read, and name it.

use crate::syntax_error::{describe, split_position, unlocated};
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
        let (place, text) = self.place();
        format!("{place}: {text}")
    }

    /// The file, with the position of a syntax error behind it, and the reason.
    pub fn place(&self) -> (String, &str) {
        match split_position(&self.message) {
            (Some(position), text) => (format!("{}:{position}", self.file), text),
            (None, text) => (self.file.clone(), text),
        }
    }
}

impl Unread {
    /// The file could not be opened or read.
    pub fn source(message: impl Into<String>) -> Self {
        Self::new("operational-error", message.into())
    }

    /// The file was read, but does not parse.
    pub fn syntax(message: impl Into<String>) -> Self {
        Self::new("parse-error", message.into())
    }

    /// A syntax error starts at its position: the report names the file.
    fn new(reason: &'static str, message: String) -> Self {
        let message = match unlocated(&message) {
            Some(text) => text.to_owned(),
            None => message,
        };
        Self { reason, message }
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

/// Parse a file for which [`may_hide_jsx`] holds once more, now with JSX.
pub fn parse_with_jsx<T>(
    file: &Path,
    source: &str,
    collect: impl for<'a> FnOnce(&Program<'a>, &str) -> T,
) -> Result<T, Unread> {
    let source_type = SourceType::from_path(file).unwrap_or_default();
    let allocator = Allocator::default();
    let parsed = crate::ast::parse(file, &allocator, source, source_type.with_jsx(true));
    if parsed.fatal_error || !parsed.diagnostics.is_empty() {
        return Err(Unread::syntax(describe(source, &parsed.diagnostics)));
    }
    Ok(collect(&parsed.program, source))
}
