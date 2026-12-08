use super::super::distinct_group::{
    skip_comment_source as skip_comment, skip_opaque_source as skip_opaque,
};
use sqlparser::{
    dialect::{Dialect, PostgreSqlDialect},
    tokenizer::Location,
};
use std::collections::BTreeMap;

pub(super) struct Insertion {
    pub(super) offset: usize,
    pub(super) prepared: Location,
}

pub(super) fn separator_locations(sql: &str) -> Vec<Insertion> {
    let mut insertions = Vec::new();
    let mut columns_by_line = BTreeMap::<u64, Vec<u64>>::new();
    let mut line = 1;
    let mut column = 1;
    let mut at = 0;
    let mut previous_character = None;
    while at < sql.len() {
        let next_char = sql[at..].chars().next().expect("valid character boundary");
        if sql[at..].starts_with("/*") || sql[at..].starts_with("--") {
            let end = skip_comment(sql, at).expect("comment opener");
            if previous_character
                .is_some_and(|character| PostgreSqlDialect {}.is_custom_operator_part(character))
            {
                push_insertion(&mut insertions, &mut columns_by_line, at, line, column);
            }
            advance(&sql[at..end], &mut line, &mut column);
            previous_character = sql[at..end].chars().next_back();
            at = end;
        } else if let Some(end) = skip_opaque(sql, at) {
            let end = end.min(sql.len());
            advance(&sql[at..end], &mut line, &mut column);
            previous_character = sql[at..end].chars().next_back();
            at = end;
        } else if is_pg_operator_char(next_char) {
            let mut run_end = at + next_char.len_utf8();
            while run_end < sql.len()
                && !sql[run_end..].starts_with("/*")
                && !sql[run_end..].starts_with("--")
                && sql[run_end..]
                    .chars()
                    .next()
                    .is_some_and(is_pg_operator_char)
            {
                run_end += sql[run_end..]
                    .chars()
                    .next()
                    .expect("operator char")
                    .len_utf8();
            }
            for split in trailing_sign_splits(&sql[at..run_end]) {
                push_insertion(
                    &mut insertions,
                    &mut columns_by_line,
                    at + split,
                    line,
                    column + split as u64,
                );
            }
            advance(&sql[at..run_end], &mut line, &mut column);
            previous_character = sql[at..run_end].chars().next_back();
            at = run_end;
        } else {
            advance_char(next_char, &mut line, &mut column);
            previous_character = Some(next_char);
            at += next_char.len_utf8();
        }
    }
    insertions
}

fn push_insertion(
    insertions: &mut Vec<Insertion>,
    columns_by_line: &mut BTreeMap<u64, Vec<u64>>,
    offset: usize,
    line: u64,
    original_column: u64,
) {
    let prepared_column = original_column
        + columns_by_line
            .get(&line)
            .map_or(0, |columns| columns.len() as u64);
    let prepared = Location {
        line,
        column: prepared_column,
    };
    columns_by_line
        .entry(line)
        .or_default()
        .push(prepared_column);
    insertions.push(Insertion { offset, prepared });
}

fn trailing_sign_splits(run: &str) -> Vec<usize> {
    let bytes = run.as_bytes();
    let mut splits = Vec::new();
    let mut start = 0;
    while start < bytes.len() {
        let mut end = bytes.len();
        while end - start > 1 && matches!(bytes[end - 1], b'+' | b'-') {
            if bytes[start..end - 1]
                .iter()
                .any(|byte| is_qualifying_op_byte(*byte))
            {
                break;
            }
            end -= 1;
        }
        if end < bytes.len() {
            splits.push(end);
        }
        start = end;
    }
    splits
}

fn is_pg_operator_char(character: char) -> bool {
    matches!(
        character,
        '+' | '-'
            | '*'
            | '/'
            | '<'
            | '='
            | '>'
            | '~'
            | '!'
            | '@'
            | '#'
            | '%'
            | '^'
            | '&'
            | '|'
            | '`'
            | '?'
    )
}

fn is_qualifying_op_byte(byte: u8) -> bool {
    matches!(
        byte,
        b'~' | b'!' | b'@' | b'#' | b'%' | b'^' | b'&' | b'|' | b'`' | b'?'
    )
}

fn advance(text: &str, line: &mut u64, column: &mut u64) {
    for character in text.chars() {
        advance_char(character, line, column);
    }
}

fn advance_char(character: char, line: &mut u64, column: &mut u64) {
    if character == '\n' {
        *line += 1;
        *column = 1;
    } else {
        *column += 1;
    }
}
