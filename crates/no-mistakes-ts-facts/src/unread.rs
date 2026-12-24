//! Reports that go on without a file they could not read, and name it.

use serde::{Deserialize, Serialize};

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
