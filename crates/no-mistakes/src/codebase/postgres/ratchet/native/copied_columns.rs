use super::super::fingerprint::reason;
use super::RatchetNativeFile;
use crate::codebase::postgres::SqlSchemaFileFacts;
use sqlparser::tokenizer::{Token, TokenWithSpan, Whitespace};
use std::collections::BTreeMap;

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

pub(super) fn reasons(source: &str, tokens: &[TokenWithSpan]) -> BTreeMap<usize, String> {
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
            Some((line + usize::from(leading), reason(comment)?.to_owned()))
        })
        .collect()
}
