mod provenance;

use super::*;
use provenance::{has_block_comment, literal_source_bytes, LiteralEscape};
use std::borrow::Cow;

#[derive(Debug)]
pub(super) struct DecodedString {
    pub(super) sql: String,
    pub(super) source_bytes: Vec<usize>,
    pub(super) dollar_quoted: bool,
    pub(super) token_count: usize,
}

pub(super) fn string_expression(
    tokens: &[&TokenWithSpan],
    source: Option<&str>,
    original: &[TokenWithSpan],
) -> Option<DecodedString> {
    let token_count = tokens.len();
    let (tokens, unicode_escape) = split_string_expression(tokens)?;
    let escape = LiteralEscape::from_token(&tokens.first()?.token, unicode_escape)?;
    let mut sql = String::new();
    let mut source_bytes = Vec::new();
    let mut previous: Option<&TokenWithSpan> = None;
    for &token in tokens {
        if let Some(previous) = previous {
            if token.span.start.line <= previous.span.end.line
                || matches!(escape, LiteralEscape::Raw)
                || !matches!(token.token, Token::SingleQuotedString(_))
                || has_block_comment(original, previous.span.end, token.span.start)
            {
                return None;
            }
        }
        let value = string_token(&token.token, escape)?;
        source_bytes.extend(
            source
                .and_then(|source| literal_source_bytes(source, token, &value, escape))
                .unwrap_or_else(|| vec![token.span.start.line as usize; value.len()]),
        );
        sql.push_str(&value);
        previous = Some(token);
    }
    (!source_bytes.is_empty()).then_some(DecodedString {
        sql,
        source_bytes,
        dollar_quoted: matches!(escape, LiteralEscape::Raw),
        token_count,
    })
}

pub(super) fn leading_string_expression(
    tokens: &[&TokenWithSpan],
    source: Option<&str>,
    original: &[TokenWithSpan],
) -> Option<(usize, DecodedString)> {
    let start = tokens
        .iter()
        .position(|token| raw_string_token(&token.token).is_some())?;
    let literal_end = tokens[start..]
        .iter()
        .position(|token| raw_string_token(&token.token).is_none())
        .map_or(tokens.len(), |count| start + count);
    let end = if tokens
        .get(literal_end..literal_end + 2)
        .and_then(unicode_escape_character)
        .is_some()
    {
        literal_end + 2
    } else {
        literal_end
    };
    Some((
        start,
        string_expression(&tokens[start..end], source, original)?,
    ))
}

fn split_string_expression<'a>(
    tokens: &'a [&'a TokenWithSpan],
) -> Option<(&'a [&'a TokenWithSpan], Option<char>)> {
    let literal_end = tokens
        .iter()
        .position(|token| raw_string_token(&token.token).is_none())
        .unwrap_or(tokens.len());
    if literal_end == 0 {
        return None;
    }
    let suffix = &tokens[literal_end..];
    if suffix.is_empty() {
        return Some((tokens, None));
    }
    let escape = unicode_escape_character(suffix)?;
    matches!(tokens[0].token, Token::UnicodeStringLiteral(_))
        .then_some((&tokens[..literal_end], Some(escape)))
}

fn unicode_escape_character(tokens: &[&TokenWithSpan]) -> Option<char> {
    if tokens.len() != 2 || !word(tokens[0], "UESCAPE") {
        return None;
    }
    let Token::SingleQuotedString(value) = &tokens[1].token else {
        return None;
    };
    let mut chars = value.chars();
    let escape = chars.next()?;
    (chars.next().is_none()
        && !escape.is_ascii_hexdigit()
        && !matches!(escape, '+' | '\'' | '"')
        && !escape.is_whitespace())
    .then_some(escape)
}

fn string_token(token: &Token, escape: LiteralEscape) -> Option<Cow<'_, str>> {
    let value = raw_string_token(token)?;
    match escape {
        LiteralEscape::Unicode(marker) if matches!(token, Token::SingleQuotedString(_)) => {
            crate::parse::unicode::decode_unicode_escapes(value, marker).map(Cow::Owned)
        }
        LiteralEscape::Unicode(marker) => decode_unicode_string(value, marker).map(Cow::Owned),
        LiteralEscape::Escaped if matches!(token, Token::SingleQuotedString(_)) => {
            crate::source::adjacent_strings::escape::decode(value).map(Cow::Owned)
        }
        _ => Some(Cow::Borrowed(value)),
    }
}

pub(super) fn raw_string_token(token: &Token) -> Option<&str> {
    match token {
        Token::SingleQuotedString(value)
        | Token::EscapedStringLiteral(value)
        | Token::UnicodeStringLiteral(value) => Some(value),
        Token::DollarQuotedString(value) => Some(&value.value),
        _ => None,
    }
}

pub(super) fn decode_unicode_string(value: &str, escape: char) -> Option<String> {
    super::super::super::parse::unicode::decode_unicode_string(value, escape)
}

pub(super) struct NormalizedFormat {
    pub sql: String,
    pub concrete: bool,
}

pub(super) fn normalize_format(template: &str) -> NormalizedFormat {
    let mut out = String::new();
    let mut concrete = true;
    let mut chars = template.chars().peekable();
    while let Some(character) = chars.next() {
        if character != '%' {
            out.push(character);
            continue;
        }
        if chars.next_if_eq(&'%').is_some() {
            out.push('%');
            continue;
        }
        let mut directive = String::new();
        let mut replaced = false;
        while let Some(next) = chars.peek().copied() {
            if matches!(next, 'I' | 'L' | 's') {
                chars.next();
                let replacement = if next == 'I' {
                    "dynamic_identifier"
                } else if next == 'L' {
                    "'dynamic_literal'"
                } else {
                    "dynamic_value"
                };
                out.push_str(replacement);
                // Identifier/string placeholders preserve policy shape, not live identity.
                concrete &= next == 'L';
                replaced = true;
                break;
            }
            if next.is_ascii_digit() || matches!(next, '$' | '-' | '*') {
                directive.push(next);
                chars.next();
                continue;
            }
            break;
        }
        if !replaced {
            out.push('%');
            out.push_str(&directive);
        }
    }
    NormalizedFormat { sql: out, concrete }
}
