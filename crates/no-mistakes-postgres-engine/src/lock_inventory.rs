mod catalog;
mod compare;
mod embedded;
mod helpers;
mod places;
pub mod reasons;
mod report;
mod sql;
#[cfg(test)]
mod tests;
mod types;

pub use compare::{baseline_site_identity, compare_baseline};
pub use embedded::{hands_off_to_followed_helper, record_embedded_calls, Positions};
pub use helpers::LockHelperNames;
pub use places::places;
pub use report::build_report;
use sql::sql_helper;
pub use sql::{helper_site, record_sql_statement};
pub use types::*;

#[derive(Default)]
pub struct FileInventory {
    pub sites: Vec<Occurrence>,
    pub gaps: Vec<Gap>,
    // Full call spelling to runtime spelling for pre-8062 allowances.
    runtime_calls: std::collections::BTreeMap<String, String>,
    pub reason_lines: std::collections::BTreeMap<usize, reasons::Reason>,
    pub(crate) parse_failure_lines: std::collections::BTreeSet<usize>,
    pub scan_failure: Option<&'static str>,
    pub native_scan_failed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Gap {
    pub line: usize,
    pub reason: &'static str,
    pub fingerprint: String,
    pub query: Option<QueryGap>,
}

pub type QueryGap = ((u32, u32), crate::SqlResidualReason);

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

pub(super) fn raw_sql_tail(source: &str, line: usize, column: usize) -> String {
    let mut lines = source.lines().skip(line.saturating_sub(1));
    let Some(first_line) = lines.next() else {
        return String::new();
    };
    let byte_col = first_line
        .char_indices()
        .nth(column.saturating_sub(1))
        .map_or(first_line.len(), |(index, _)| index);
    let start = first_line[..byte_col].rfind(';').map_or(0, |i| i + 1);
    let mut slice = first_line[start..].to_owned();
    for rest in lines {
        slice.push('\n');
        slice.push_str(rest);
    }
    let normalized = normalize_whitespace(&slice);
    if normalized.is_empty() {
        String::new()
    } else {
        format!("sql:{normalized}")
    }
}

pub(super) fn split_sql_statements(
    tokens: &[sqlparser::tokenizer::TokenWithSpan],
) -> Vec<&[sqlparser::tokenizer::TokenWithSpan]> {
    use sqlparser::tokenizer::Token;

    let mut out = Vec::new();
    let (mut start, mut is_create, mut in_routine, mut begin_depth, mut paren_depth) =
        (0usize, false, false, 0usize, 0usize);
    for (index, token) in tokens.iter().enumerate() {
        match &token.token {
            Token::LParen => paren_depth += 1,
            Token::RParen => paren_depth = paren_depth.saturating_sub(1),
            Token::Word(word) if word.quote_style.is_none() => {
                if !is_create && !in_routine && word.value.eq_ignore_ascii_case("create") {
                    is_create = true;
                } else if is_create
                    && (word.value.eq_ignore_ascii_case("function")
                        || word.value.eq_ignore_ascii_case("procedure"))
                {
                    in_routine = true;
                } else if in_routine
                    && ((begin_depth == 0
                        && paren_depth == 0
                        && word.value.eq_ignore_ascii_case("begin"))
                        || (begin_depth > 0
                            && (word.value.eq_ignore_ascii_case("begin")
                                || word.value.eq_ignore_ascii_case("case"))))
                {
                    begin_depth += 1;
                } else if in_routine && begin_depth > 0 && word.value.eq_ignore_ascii_case("end") {
                    begin_depth -= 1;
                }
            }
            Token::SemiColon if begin_depth == 0 => {
                out.push(&tokens[start..index]);
                (start, is_create, in_routine, paren_depth) = (index + 1, false, false, 0);
            }
            _ => {}
        }
    }
    if start < tokens.len() {
        out.push(&tokens[start..]);
    }
    out
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Occurrence {
    pub line: usize,
    pub column: usize,
    /// From [`places`]: tells locks in inserted text apart when they share
    /// `column`, their byte offset, and sorts them in the order of the SQL.
    /// 0 elsewhere.
    pub inserted_row: usize,
    pub category: String,
    pub fingerprint: String,
    pub legacy_fingerprint: Option<String>,
    pub routine_reason: Option<Option<reasons::Reason>>,
}
