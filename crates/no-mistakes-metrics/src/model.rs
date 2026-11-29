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
        let bytes = source.as_bytes();
        let mut chars = source.char_indices();
        while let Some((idx, ch)) = chars.next() {
            match ch {
                '\n' | '\u{2028}' | '\u{2029}' => {
                    line_starts.push((idx + ch.len_utf8()) as u32);
                }
                '\r' => {
                    if bytes.get(idx + 1) == Some(&b'\n') {
                        chars.next();
                        line_starts.push((idx + 2) as u32);
                    } else {
                        line_starts.push((idx + 1) as u32);
                    }
                }
                _ => {}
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

/// Assigns line-independent scope-local ordinals (`arrow#1`, `anon#1`, `class#1`, `closure#1`).
#[derive(Default)]
pub(crate) struct AnonymousNamer {
    counts: std::collections::BTreeMap<(Vec<String>, &'static str), u32>,
}

impl AnonymousNamer {
    pub(crate) fn next(&mut self, scope: &[String], kind: &'static str) -> String {
        let counter = self.counts.entry((scope.to_vec(), kind)).or_insert(0);
        *counter += 1;
        format!("{kind}#{counter}")
    }
}

/// Appends deterministic `#1`, `#2`, ... suffixes when multiple callables share a scoped name.
pub(crate) fn disambiguate_duplicate_names(functions: &mut [FunctionComplexity]) {
    let mut counts = std::collections::BTreeMap::new();
    let mut reserved = std::collections::BTreeSet::new();
    for func in functions.iter() {
        *counts.entry(func.name.clone()).or_insert(0usize) += 1;
        reserved.insert(func.name.clone());
    }
    let mut seen = std::collections::BTreeMap::new();
    for func in functions.iter_mut() {
        if counts.get(&func.name).copied().unwrap_or(0) > 1 {
            let ordinal = seen.entry(func.name.clone()).or_insert(0usize);
            loop {
                *ordinal += 1;
                let candidate = format!("{}#{ordinal}", func.name);
                if reserved.insert(candidate.clone()) {
                    func.name = candidate;
                    break;
                }
            }
        }
    }
}
