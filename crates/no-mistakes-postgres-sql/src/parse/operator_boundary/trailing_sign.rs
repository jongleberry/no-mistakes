use super::super::distinct_group::{
    skip_comment_source as skip_comment, skip_opaque_source as skip_opaque,
};
use std::borrow::Cow;

pub(in crate::parse) fn separate_trailing_sign_operators(sql: &str) -> Cow<'_, str> {
    let mut splits = Vec::new();
    let mut at = 0;
    while at < sql.len() {
        let next_char = sql[at..].chars().next().expect("valid character boundary");
        if sql[at..].starts_with("/*") || sql[at..].starts_with("--") {
            at = skip_comment(sql, at).expect("comment opener");
        } else if let Some(end) = skip_opaque(sql, at) {
            at = end.min(sql.len());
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
                splits.push(at + split);
            }
            at = run_end;
        } else {
            at += next_char.len_utf8();
        }
    }
    if splits.is_empty() {
        return Cow::Borrowed(sql);
    }
    let mut projected = String::with_capacity(sql.len() + splits.len());
    let mut previous = 0;
    for split in splits {
        projected.push_str(&sql[previous..split]);
        projected.push(' ');
        previous = split;
    }
    projected.push_str(&sql[previous..]);
    Cow::Owned(projected)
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
