use super::super::*;
use sqlparser::tokenizer::{Location, Whitespace};

pub(super) fn has_block_comment(tokens: &[TokenWithSpan], start: Location, end: Location) -> bool {
    let at = tokens.partition_point(|token| token.span.start < start);
    tokens[at..]
        .iter()
        .take_while(|token| token.span.start < end)
        .any(|token| {
            matches!(
                token.token,
                Token::Whitespace(Whitespace::MultiLineComment(_))
            )
        })
}

pub(super) fn unicode_source_bytes(
    encoded: &str,
    source_bytes: &[usize],
    escape: char,
) -> Option<(String, Vec<usize>)> {
    let mut decoded_bytes = Vec::new();
    let decoded = crate::parse::unicode::decode_unicode_escapes(encoded, escape, |at, scalar| {
        decoded_bytes.extend(std::iter::repeat_n(source_bytes[at], scalar.len_utf8()));
    })?;
    Some((decoded, decoded_bytes))
}

#[derive(Clone, Copy)]
pub(super) enum LiteralEscape {
    Raw,
    Plain,
    Escaped,
    Unicode(char),
}

impl LiteralEscape {
    pub(super) fn from_token(token: &Token, unicode_escape: Option<char>) -> Option<Self> {
        match token {
            Token::DollarQuotedString(_) => Some(Self::Raw),
            Token::SingleQuotedString(_) => Some(Self::Plain),
            Token::EscapedStringLiteral(_) => Some(Self::Escaped),
            Token::UnicodeStringLiteral(_) => Some(Self::Unicode(unicode_escape.unwrap_or('\\'))),
            _ => None,
        }
    }
}

pub(super) fn literal_source_bytes(
    source: &str,
    token: &TokenWithSpan,
    decoded: &str,
    escape: LiteralEscape,
) -> Option<Vec<usize>> {
    let start = location_offset(source, token.span.start.line, token.span.start.column)?;
    let end = location_offset(source, token.span.end.line, token.span.end.column)?;
    let raw = source.get(start..end)?;
    let content = match &token.token {
        Token::SingleQuotedString(_) => raw.get(1..raw.len().checked_sub(1)?)?,
        Token::EscapedStringLiteral(_) => raw.get(2..raw.len().checked_sub(1)?)?,
        Token::UnicodeStringLiteral(_) => raw.get(3..raw.len().checked_sub(1)?)?,
        Token::DollarQuotedString(value) => {
            let delimiter_len = value.tag.as_ref().map_or(2, |tag| tag.len() + 2);
            raw.get(delimiter_len..raw.len().checked_sub(delimiter_len)?)?
        }
        _ => return None,
    };
    map_decoded_source_bytes(content, decoded, escape, token.span.start.line as usize)
}

fn map_decoded_source_bytes(
    raw: &str,
    decoded: &str,
    escape: LiteralEscape,
    mut source_line: usize,
) -> Option<Vec<usize>> {
    let raw = raw.chars().collect::<Vec<_>>();
    let mut at = 0usize;
    let mut source_bytes = Vec::with_capacity(decoded.len());
    for character in decoded.chars() {
        let doubled_quote = raw.get(at) == Some(&'\'') && raw.get(at + 1) == Some(&'\'');
        let width = match escape {
            LiteralEscape::Raw => 1,
            LiteralEscape::Plain | LiteralEscape::Escaped | LiteralEscape::Unicode(_)
                if doubled_quote =>
            {
                2
            }
            LiteralEscape::Plain | LiteralEscape::Unicode(_) => 1,
            LiteralEscape::Escaped if raw.get(at) == Some(&'\\') => escaped_width(&raw, at),
            LiteralEscape::Escaped => 1,
        };
        let consumed = raw.get(at..at.checked_add(width)?)?;
        source_bytes.extend(std::iter::repeat_n(source_line, character.len_utf8()));
        source_line += consumed
            .iter()
            .filter(|character| **character == '\n')
            .count();
        at += width;
    }
    (at == raw.len()).then_some(source_bytes)
}

fn escaped_width(raw: &[char], at: usize) -> usize {
    match raw.get(at + 1).copied() {
        Some('u') => 6,
        Some('U') => 10,
        Some('x') => {
            2 + raw[at + 2..]
                .iter()
                .take(2)
                .take_while(|character| character.is_ascii_hexdigit())
                .count()
        }
        Some(character) if character.is_digit(8) => {
            1 + raw[at + 1..]
                .iter()
                .take(3)
                .take_while(|character| character.is_digit(8))
                .count()
        }
        Some(_) => 2,
        None => 1,
    }
}

#[cfg(test)]
mod tests;
