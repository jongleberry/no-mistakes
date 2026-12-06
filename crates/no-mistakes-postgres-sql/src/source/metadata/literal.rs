//! COMMENT literals borrow the original source and prepared parser.
use super::super::locations::Locations;
use sqlparser::{keywords::Keyword, parser::Parser, tokenizer::Token};

pub(super) fn text(
    parser: &mut Parser<'_>,
    locations: &Locations<'_>,
) -> Result<Option<String>, String> {
    let token = parser.next_token();
    match token.token {
        Token::UnicodeStringLiteral(value) => Ok(Some(value)),
        Token::Char('\0') => nonascii_unicode_escape(parser, locations, token.span),
        _ => comment_value(&token.token),
    }
}

fn nonascii_unicode_escape(
    parser: &mut Parser<'_>,
    locations: &Locations<'_>,
    span: sqlparser::tokenizer::Span,
) -> Result<Option<String>, String> {
    let source_span = locations
        .span(span)
        .ok_or("COMMENT literal source span is unavailable")?;
    let Some(body) = single_unicode_body(locations.slice(&source_span)) else {
        return Err("Invalid Unicode COMMENT escape sequence".into());
    };
    if !parser.parse_keyword(Keyword::UESCAPE) {
        return Err("Invalid Unicode COMMENT escape sequence".into());
    }
    let Token::SingleQuotedString(escape_text) = parser.next_token().token else {
        return Err("UESCAPE requires a single-quoted escape character".into());
    };
    let mut chars = escape_text.chars();
    let escape = chars
        .next()
        .ok_or("UESCAPE requires one escape character")?;
    if chars.next().is_some() || escape.is_ascii() || escape.is_whitespace() {
        return Err("Invalid UESCAPE character".into());
    }
    let decoded = crate::parse::unicode::decode_unicode_string(body, escape)
        .filter(|value| !value.contains('\0'))
        .ok_or("Invalid Unicode COMMENT escape sequence")?;
    Ok(Some(decoded))
}

fn single_unicode_body(source: &str) -> Option<&str> {
    let body = source.get(3..)?.strip_suffix('\'')?;
    let mut chars = body.chars();
    while let Some(ch) = chars.next() {
        if ch == '\'' && chars.next() != Some('\'') {
            return None;
        }
    }
    Some(body)
}

/// Non-Unicode COMMENT values use the already-prepared literal token.
fn comment_value(token: &Token) -> Result<Option<String>, String> {
    match token {
        Token::Word(word) if word.quote_style.is_none() && word.keyword == Keyword::NULL => {
            Ok(None)
        }
        Token::SingleQuotedString(value) | Token::EscapedStringLiteral(value) => {
            Ok(Some(value.clone()))
        }
        Token::DollarQuotedString(value) => Ok(Some(value.value.clone())),
        _ => Err("Expected a single-quoted COMMENT string or NULL".into()),
    }
}
