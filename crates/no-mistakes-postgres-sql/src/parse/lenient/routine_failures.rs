use super::{chunks::located_chunks, keyword_of, parse_with_sources};
use crate::types::SqlUnanalyzableStatement;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, TokenWithSpan};
use std::collections::BTreeSet;

pub fn statement_lines(
    tokens: &[TokenWithSpan],
    failures: &[SqlUnanalyzableStatement],
) -> Vec<usize> {
    let mut wrappers = BTreeSet::new();
    let mut lines = Vec::new();
    for chunk in located_chunks(tokens) {
        let Some((start, body, body_line, procedural)) = routine_body(chunk) else {
            continue;
        };
        wrappers.insert((start.line as usize, start.column as usize));
        lines.extend(
            parse_with_sources(body, procedural, false, procedural)
                .into_iter()
                .filter_map(|item| item.recovery_failure)
                .filter(|failure| failure.statement_unanalyzable)
                .map(|failure| body_line + failure.line.saturating_sub(1)),
        );
    }
    lines.extend(
        failures
            .iter()
            .filter(|failure| {
                failure.statement_unanalyzable
                    && !wrappers.contains(&(failure.line, failure.column))
            })
            .map(|failure| failure.line),
    );
    lines.sort_unstable();
    lines
}

fn routine_body(
    tokens: &[TokenWithSpan],
) -> Option<(sqlparser::tokenizer::Location, &str, usize, bool)> {
    let mut code = tokens
        .iter()
        .filter(|token| !matches!(token.token, Token::Whitespace(_)))
        .peekable();
    let start = code.next()?;
    if keyword_of(&start.token) != Some(Keyword::CREATE) {
        return None;
    }
    let mut kind = keyword_of(&code.next()?.token)?;
    if kind == Keyword::OR {
        if keyword_of(&code.next()?.token) != Some(Keyword::REPLACE) {
            return None;
        }
        kind = keyword_of(&code.next()?.token)?;
    }
    if !matches!(kind, Keyword::FUNCTION | Keyword::PROCEDURE) {
        return None;
    }
    let mut depth = 0usize;
    let mut body = None;
    let mut language = None;
    while let Some(token) = code.next() {
        match &token.token {
            Token::LParen => depth += 1,
            Token::RParen => depth = depth.saturating_sub(1),
            _ if depth > 0 => {}
            Token::Word(word) if word.quote_style.is_none() && word.keyword == Keyword::AS => {
                body = match code.peek()? {
                    TokenWithSpan {
                        token: Token::DollarQuotedString(value),
                        span,
                    } => Some((value.value.as_str(), span.start.line as usize)),
                    TokenWithSpan {
                        token: Token::SingleQuotedString(value),
                        span,
                    } => Some((value.as_str(), span.start.line as usize)),
                    _ => None,
                };
            }
            Token::Word(word)
                if word.quote_style.is_none() && word.keyword == Keyword::LANGUAGE =>
            {
                if let Token::Word(name) = &code.peek()?.token {
                    language = Some(if name.quote_style.is_some() {
                        name.value.clone()
                    } else {
                        name.value.to_ascii_lowercase()
                    });
                }
            }
            _ => {}
        }
    }
    let (body, line) = body?;
    let procedural = match language.as_deref()? {
        "plpgsql" => true,
        "sql" => false,
        _ => return None,
    };
    Some((start.span.start, body, line, procedural))
}
