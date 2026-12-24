//! `format('...', a, b)` with a literal template. The arguments can be any expression.
use super::literal::{normalize_format, string_expression};
use super::{word, DynamicSql, Origin, Token, TokenWithSpan};

/// Whether an expression joins texts or adds numbers, so that its result is unknown.
pub(super) fn computes(tokens: &[&TokenWithSpan]) -> bool {
    tokens
        .iter()
        .any(|token| matches!(token.token, Token::StringConcat | Token::Plus))
}

pub(super) fn static_format(
    tokens: &[&TokenWithSpan],
    original: &[TokenWithSpan],
    origin: Origin,
) -> Option<DynamicSql> {
    let start = argument_start(tokens)?;
    let mut end = tokens.len().saturating_sub(1);
    let mut comma = None;
    let mut depth = 0_usize;
    for (at, token) in tokens.iter().enumerate().skip(start) {
        match token.token {
            Token::LParen => depth += 1,
            Token::RParen if depth == 0 => {
                end = at;
                break;
            }
            Token::RParen => depth -= 1,
            Token::Comma if depth == 0 => comma = comma.or(Some(at)),
            _ => {}
        }
    }
    if computes(&tokens[end..]) {
        return None;
    }
    let template = tokens.get(start..comma.unwrap_or(end))?;
    let normalized = normalize_format(&string_expression(template, None, original)?.sql);
    let mut value = DynamicSql::anchored(normalized.sql, origin.line);
    value.anchor_offset = origin.offset;
    value.executed = normalized.concrete;
    value.concrete = normalized.concrete;
    Some(value)
}

fn argument_start(tokens: &[&TokenWithSpan]) -> Option<usize> {
    if tokens.len() >= 3 && word(tokens[0], "FORMAT") && matches!(tokens[1].token, Token::LParen) {
        return Some(2);
    }
    (tokens.len() >= 5
        && word(tokens[0], "pg_catalog")
        && matches!(tokens[1].token, Token::Period)
        && word(tokens[2], "FORMAT")
        && matches!(tokens[3].token, Token::LParen))
    .then_some(4)
}
