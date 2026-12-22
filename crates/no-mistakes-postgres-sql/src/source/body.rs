//! Map a distinct DO program back to its original literal without reparsing SQL.
use super::locations::Locations;
use super::types::{PostgresSqlBodyEncoding, PostgresSqlDecodedBodySlice, PostgresSqlSpan};
use sqlparser::tokenizer::Token;
use std::borrow::Cow;

pub(super) struct Body<'a> {
    pub sql: Cow<'a, str>,
    pub start: usize,
    pub end: usize,
    pub encoding: PostgresSqlBodyEncoding,
    /// Maps each decoded byte index (and `sql.len()`) to its original source byte offset.
    /// Empty for dollar-quoted bodies whose mapping is `self.start + decoded`.
    offsets: Vec<usize>,
}

impl Body<'_> {
    pub(super) fn offset(&self, decoded: usize) -> Option<usize> {
        if decoded > self.sql.len() {
            return None;
        }
        if self.offsets.is_empty() {
            return Some(self.start + decoded);
        }
        self.offsets.get(decoded).copied()
    }

    pub(super) fn decoded_slice(
        &self,
        span: &PostgresSqlSpan,
        local: &Locations<'_>,
    ) -> Option<PostgresSqlDecodedBodySlice> {
        let start = self.decoded_offset(span.start.offset)?;
        let end = self.decoded_offset(span.end.offset)?;
        (start <= end).then(|| PostgresSqlDecodedBodySlice {
            span: local.range(start, end),
            sql: self.sql[start..end].to_string(),
        })
    }

    fn decoded_offset(&self, source_offset: usize) -> Option<usize> {
        if self.offsets.is_empty() {
            let decoded = source_offset.checked_sub(self.start)?;
            return (source_offset <= self.end && self.sql.is_char_boundary(decoded))
                .then_some(decoded);
        }
        let index = self
            .offsets
            .partition_point(|offset| *offset < source_offset);
        (self.offsets.get(index) == Some(&source_offset) && self.sql.is_char_boundary(index))
            .then_some(index)
    }
}

pub(super) fn decode<'a>(
    token: &Token,
    span: &PostgresSqlSpan,
    source: &'a str,
) -> Result<Body<'a>, String> {
    let (leading, trailing, expected, encoding) =
        match token {
            Token::DollarQuotedString(body) => {
                let delimiter = body.tag.as_ref().map_or(2, |tag| tag.len() + 2);
                (
                    delimiter,
                    delimiter,
                    body.value.as_str(),
                    PostgresSqlBodyEncoding::DollarQuoted,
                )
            }
            Token::SingleQuotedString(body) => {
                (1, 1, body.as_str(), PostgresSqlBodyEncoding::SingleQuoted)
            }
            Token::EscapedStringLiteral(body) => {
                (2, 1, body.as_str(), PostgresSqlBodyEncoding::EscapedString)
            }
            _ => return Err(
                "DO source facts require a dollar-quoted, single-quoted, or escaped-string body"
                    .into(),
            ),
        };
    let start = span
        .start
        .offset
        .checked_add(leading)
        .ok_or("DO body source span is unavailable")?;
    let end = span
        .end
        .offset
        .checked_sub(trailing)
        .ok_or("DO body source span is unavailable")?;
    if encoding == PostgresSqlBodyEncoding::EscapedString
        && (!matches!(source.get(span.start.offset..start), Some("E'" | "e'"))
            || source.get(end..span.end.offset) != Some("'"))
    {
        return Err("DO body source span is unavailable".into());
    }
    let raw = source
        .get(start..end)
        .ok_or("DO body source span is unavailable")?;
    let (sql, offsets) = match encoding {
        PostgresSqlBodyEncoding::DollarQuoted => (Cow::Borrowed(raw), Vec::new()),
        PostgresSqlBodyEncoding::SingleQuoted => decode_single_quoted(raw, start, end),
        PostgresSqlBodyEncoding::EscapedString => decode_escaped_string(raw, start, end)
            .ok_or("DO body spelling cannot be mapped to original source")?,
    };
    if sql != expected {
        return Err("DO body spelling cannot be mapped to original source".into());
    }
    Ok(Body {
        sql,
        start,
        end,
        encoding,
        offsets,
    })
}

fn decode_single_quoted(raw: &str, start: usize, end: usize) -> (Cow<'static, str>, Vec<usize>) {
    let mut decoded = String::with_capacity(raw.len());
    let mut offsets = Vec::with_capacity(raw.len() + 1);
    let mut at = 0;
    while at < raw.len() {
        let value = raw[at..].chars().next().unwrap();
        let width = value.len_utf8();
        let consumed = if value == '\'' && raw[at..].starts_with("''") {
            2
        } else {
            width
        };
        decoded.push(value);
        offsets.extend(std::iter::repeat_n(start + at, width));
        at += consumed;
    }
    offsets.push(end);
    (Cow::Owned(decoded), offsets)
}

fn decode_escaped_string(
    raw: &str,
    start: usize,
    end: usize,
) -> Option<(Cow<'static, str>, Vec<usize>)> {
    let mut plain = String::with_capacity(raw.len());
    let mut plain_offsets = Vec::with_capacity(raw.len());
    let mut chars = raw.char_indices().peekable();
    while let Some((at, character)) = chars.next() {
        plain.push(character);
        plain_offsets.extend(std::iter::repeat_n(start + at, character.len_utf8()));
        if character == '\\' {
            let (next_at, next_char) = chars.next()?;
            plain.push(next_char);
            plain_offsets.extend(std::iter::repeat_n(start + next_at, next_char.len_utf8()));
        } else if character == '\'' && chars.peek().is_some_and(|(_, next)| *next == '\'') {
            chars.next();
        }
    }
    let mut bytes = Vec::with_capacity(plain.len());
    let mut offsets = Vec::with_capacity(plain.len() + 1);
    super::adjacent_strings::escape::append(&plain, &mut bytes, |at, width| {
        offsets.extend(std::iter::repeat_n(plain_offsets[at], width));
    })?;
    offsets.push(end);
    let decoded = String::from_utf8(bytes).ok()?;
    Some((Cow::Owned(decoded), offsets))
}
