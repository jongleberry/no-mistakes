//! Shared per-function complexity types and source line-index lookup.

use serde::{Deserialize, Serialize};

/// Per-function cyclomatic complexity record aligned with source line spans.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FunctionComplexity {
    pub file: String,
    pub name: String,
    pub start_line: u32,
    pub end_line: u32,
    pub complexity: u32,
}

/// Configuration knobs for complexity walks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComplexityOptions {
    /// Whether JS/TS optional chaining (`?.`) counts as a decision point (default: `false`).
    #[serde(default)]
    pub count_optional_chaining: bool,
}

pub(crate) struct LineIndex {
    line_starts: Vec<u32>,
    source_len: u32,
}

impl LineIndex {
    pub(crate) fn new(source: &str) -> Self {
        let mut line_starts = vec![0u32];
        for (idx, byte) in source.bytes().enumerate() {
            if byte == b'\n' {
                line_starts.push((idx + 1) as u32);
            }
        }
        Self {
            line_starts,
            source_len: source.len() as u32,
        }
    }

    /// Converts a byte offset into a 1-based line number.
    pub(crate) fn line_of(&self, offset: u32) -> u32 {
        let clamped = offset.min(self.source_len);
        self.line_starts.partition_point(|&start| start <= clamped) as u32
    }

    /// Converts an exclusive end byte offset into an inclusive 1-based end line.
    pub(crate) fn end_line_of(&self, start: u32, end: u32) -> u32 {
        let inclusive_end = end.saturating_sub(1).max(start);
        self.line_of(inclusive_end)
    }
}
