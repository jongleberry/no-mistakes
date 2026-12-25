//! Reports that go on without a file they could not read, and name it.

use crate::syntax_error::{split_position, unlocated};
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
        Self {
            reason: "operational-error",
            message: message.into(),
        }
    }

    /// The file was read, but does not parse. The message starts at the position
    /// of the syntax error, because the report names the file.
    pub fn syntax(message: impl Into<String>) -> Self {
        let message = message.into();
        let message = unlocated(&message).map_or(message.clone(), str::to_owned);
        Self {
            reason: "parse-error",
            message,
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
