use sqlparser::ast::DollarQuotedString;
use sqlparser::tokenizer::{Token, TokenWithSpan};

pub(super) fn start_line(code: &[&TokenWithSpan]) -> usize {
    code.first()
        .map_or(1, |token| token.span.start.line as usize)
}

pub(super) fn start_column(code: &[&TokenWithSpan]) -> usize {
    code.first()
        .map_or(0, |token| token.span.start.column as usize)
}

pub(super) fn body_position(
    outer: &TokenWithSpan,
    body: &DollarQuotedString,
    code: &[&TokenWithSpan],
) -> (usize, usize) {
    body_offset(outer, body, code.first().copied())
}

pub(super) struct BodySpan {
    pub(super) start: (usize, usize),
    pub(super) end: (usize, usize),
    pub(super) order: Vec<usize>,
}

pub(super) fn body_span(
    outer: &TokenWithSpan,
    body: &DollarQuotedString,
    code: &[&TokenWithSpan],
    order: Vec<usize>,
) -> BodySpan {
    let start = body_offset(outer, body, code.first().copied());
    let end = code
        .last()
        .map_or(start, |last| body_end(outer, body, last));
    BodySpan { start, end, order }
}

fn body_offset(
    outer: &TokenWithSpan,
    body: &DollarQuotedString,
    token: Option<&TokenWithSpan>,
) -> (usize, usize) {
    let line = token.map_or(1, |t| t.span.start.line as usize);
    let col = token.map_or(0, |t| t.span.start.column as usize);
    let column = if line == 1 {
        outer.span.start.column as usize
            + body.tag.as_ref().map_or(2, |tag| tag.chars().count() + 2)
            + col
            - 1
    } else {
        col
    };
    (outer.span.start.line as usize + line - 1, column)
}

fn body_end(
    outer: &TokenWithSpan,
    body: &DollarQuotedString,
    token: &TokenWithSpan,
) -> (usize, usize) {
    let line = token.span.end.line as usize;
    let col = token.span.end.column as usize;
    let column = if line == 1 {
        outer.span.start.column as usize
            + body.tag.as_ref().map_or(2, |tag| tag.chars().count() + 2)
            + col
            - 1
    } else {
        col
    };
    (outer.span.start.line as usize + line - 1, column)
}

pub(super) fn word(token: &TokenWithSpan, expected: &str) -> bool {
    matches!(&token.token, Token::Word(word) if word.quote_style.is_none() && word.value.eq_ignore_ascii_case(expected))
}

pub(super) fn object_name(tokens: &[&TokenWithSpan], mut cursor: usize) -> (String, usize) {
    let mut parts = Vec::new();
    while let Some(Token::Word(word)) = tokens.get(cursor).map(|t| &t.token) {
        parts.push(if word.quote_style.is_some() {
            word.value.clone()
        } else {
            word.value.to_ascii_lowercase()
        });
        cursor += 1;
        if !matches!(tokens.get(cursor).map(|t| &t.token), Some(Token::Period)) {
            break;
        }
        cursor += 1;
    }
    (parts.join("."), cursor)
}
