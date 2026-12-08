mod compare;
mod embedded;
mod helpers;
pub mod reasons;
mod report;
mod sql;
#[cfg(test)]
mod tests;
mod types;

pub use compare::{baseline_site_identity, compare_baseline};
pub use embedded::{record_embedded_calls, Positions};
pub use helpers::LockHelperNames;
pub use report::build_report;
pub use sql::record_sql_statement;
use sql::sql_helper;
pub use types::*;

#[derive(Default)]
pub struct FileInventory {
    pub sites: Vec<Occurrence>,
    pub gaps: Vec<Gap>,
    pub reason_lines: std::collections::BTreeSet<usize>,
    pub(crate) parse_failure_lines: std::collections::BTreeSet<usize>,
    pub scan_failure: Option<&'static str>,
    pub native_scan_failed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Gap {
    pub line: usize,
    pub reason: &'static str,
    pub fingerprint: String,
}

const PARSE_GAP: &str = "SQL could not be parsed completely";
const ROUTINE_GAP: &str = "stored routine body could not be resolved";

pub(crate) fn normalize_whitespace(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut pending_space = false;
    for ch in text.chars() {
        if ch.is_whitespace() {
            pending_space = !out.is_empty();
            continue;
        }
        let is_punct = matches!(
            ch,
            '(' | ')' | '[' | ']' | '{' | '}' | ',' | '.' | ';' | ':'
        );
        if pending_space && !is_punct && !out.ends_with(['(', '[', '{', ',', '.', ';', ':']) {
            out.push(' ');
        }
        pending_space = false;
        out.push(ch);
    }
    out
}

/// Returns the prefix of `slice` up to the first `;` outside single or double quotes,
/// keeping the entire tail when a quote is unterminated.
pub(super) fn first_unquoted_statement(slice: &str) -> &str {
    let mut quote = None;
    let mut chars = slice.char_indices().peekable();
    while let Some((index, ch)) = chars.next() {
        match quote {
            Some(delim) if ch == delim => {
                if chars.peek().is_some_and(|&(_, next)| next == delim) {
                    chars.next();
                } else {
                    quote = None;
                }
            }
            Some(_) => {}
            None if ch == '\'' || ch == '"' => quote = Some(ch),
            None if ch == ';' => return &slice[..index],
            None => {}
        }
    }
    slice
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Occurrence {
    pub line: usize,
    pub column: usize,
    pub category: String,
    pub fingerprint: String,
}
