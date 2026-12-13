use super::super::fingerprint::reason;
use super::RatchetNativeFile;
use crate::codebase::postgres::SqlSchemaFileFacts;
use sqlparser::tokenizer::{Token, TokenWithSpan, Whitespace};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ReasonDirective {
    pub(super) target_line: usize,
    pub(super) column: Option<usize>,
    pub(super) reason: String,
}

pub(super) fn collect_gaps<'a>(
    file: &'a SqlSchemaFileFacts,
    prepared: &'a RatchetNativeFile,
    gaps: &mut BTreeMap<(usize, usize, &'a str), bool>,
) {
    let mut used = vec![false; prepared.statement_gap_keys.len()];
    for event in file
        .schema_events
        .iter()
        .filter(|event| event.kind.is_copied_column_like_gap())
    {
        let on_line = |&(idx, (span, _)): &(usize, &(sqlparser::tokenizer::Span, String))| {
            !used[idx]
                && span.start.line as usize <= event.line
                && event.line <= span.end.line as usize
        };
        let matched = prepared
            .statement_gap_keys
            .iter()
            .enumerate()
            .filter(on_line)
            .find(|(_, (_, key))| key.contains("\0like\0"))
            .or_else(|| prepared.statement_gap_keys.iter().enumerate().find(on_line));
        let (line, column, key) = match matched {
            Some((idx, (span, key))) => {
                used[idx] = true;
                (
                    span.start.line as usize,
                    span.start.column as usize,
                    key.as_str(),
                )
            }
            None => (event.line, 1, "CREATE TABLE LIKE"),
        };
        gaps.entry((line, column, key)).or_insert(false);
    }
}

pub(super) fn reasons(source: &str, tokens: &[TokenWithSpan]) -> Vec<ReasonDirective> {
    let lines = source.lines().collect::<Vec<_>>();
    tokens
        .iter()
        .filter_map(|token| {
            let Token::Whitespace(Whitespace::SingleLineComment { comment, prefix }) = &token.token
            else {
                return None;
            };
            if prefix != "--" {
                return None;
            }
            let line = token.span.start.line as usize;
            let column = token.span.start.column as usize;
            let leading = lines
                .get(line.checked_sub(1)?)?
                .chars()
                .take(column.saturating_sub(1))
                .all(char::is_whitespace);
            Some(ReasonDirective {
                target_line: line + usize::from(leading),
                column: (!leading).then_some(column),
                reason: reason(comment)?.to_owned(),
            })
        })
        .collect()
}

pub(super) fn statement_start(
    prepared: &RatchetNativeFile,
    (line, column): (usize, usize),
) -> (usize, usize) {
    let point = (line as u64, column as u64).into();
    let index = prepared
        .statements
        .partition_point(|(span, _)| span.end <= point);
    prepared
        .statements
        .get(index)
        .filter(|(span, _)| span.start <= point && point < span.end)
        .map_or((line, column), |(span, _)| {
            (span.start.line as usize, span.start.column as usize)
        })
}

pub(super) fn resolve_reasons(
    prepared: &RatchetNativeFile,
    gaps: impl Iterator<Item = (usize, usize)>,
) -> BTreeMap<(usize, usize), String> {
    if prepared.reasons.is_empty() {
        return BTreeMap::new();
    }
    let mut columns_by_line = BTreeMap::<usize, BTreeSet<usize>>::new();
    for (span, _) in &prepared.statements {
        columns_by_line
            .entry(span.start.line as usize)
            .or_default()
            .insert(span.start.column as usize);
    }
    for pos in gaps {
        let (line, column) = statement_start(prepared, pos);
        columns_by_line.entry(line).or_default().insert(column);
    }
    let mut bound = BTreeMap::new();
    for directive in &prepared.reasons {
        let Some(columns) = columns_by_line.get(&directive.target_line) else {
            continue;
        };
        let target = match directive.column {
            None => columns.first().copied(),
            Some(comment_col) => columns.range(..comment_col).next_back().copied(),
        };
        if let Some(column) = target {
            bound.insert((directive.target_line, column), directive.reason.clone());
        }
    }
    bound
}
