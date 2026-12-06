use crate::source::adjacent_strings::ContinuationGap;
use sqlparser::tokenizer::{Token, TokenWithSpan};
use std::{iter::Peekable, str::CharIndices};

pub(in crate::parse) enum EscapeClause {
    Absent,
    Valid(char),
    Malformed,
}

pub(in crate::parse) fn escape_after(tokens: &[TokenWithSpan], at: usize) -> EscapeClause {
    escape_after_with_end(tokens, at, true).0
}

pub(in crate::parse) fn escape_after_with_end(
    tokens: &[TokenWithSpan],
    mut at: usize,
    decode_escaped: bool,
) -> (EscapeClause, usize) {
    at = continuations(tokens, at)
        .last()
        .map_or(at, |(index, _)| index + 1);
    while matches!(
        tokens.get(at).map(|token| &token.token),
        Some(Token::Whitespace(_))
    ) {
        at += 1;
    }
    let Some(token) = tokens.get(at) else {
        return (EscapeClause::Absent, at);
    };
    if !matches!(&token.token, Token::Word(word) if word.quote_style.is_none() && word.value.eq_ignore_ascii_case("UESCAPE"))
    {
        return (EscapeClause::Absent, at);
    }
    at += 1;
    while matches!(
        tokens.get(at).map(|token| &token.token),
        Some(Token::Whitespace(_))
    ) {
        at += 1;
    }
    let Some(token) = tokens.get(at).map(|token| &token.token) else {
        return (EscapeClause::Malformed, at);
    };
    let Token::SingleQuotedString(value) = token else {
        let clause = match token {
            Token::EscapedStringLiteral(value) if decode_escaped => {
                crate::source::adjacent_strings::escape::decode(value)
                    .as_deref()
                    .and_then(escape_char)
                    .map_or(EscapeClause::Malformed, EscapeClause::Valid)
            }
            _ => escape_token(token).map_or(EscapeClause::Malformed, EscapeClause::Valid),
        };
        return (clause, at + 1);
    };
    let mut clause_end = at + 1;
    let mut value = std::borrow::Cow::Borrowed(value.as_str());
    for (next_at, next) in continuations(tokens, at + 1) {
        value.to_mut().push_str(next);
        clause_end = next_at + 1;
    }
    let clause = escape_char(&value).map_or(EscapeClause::Malformed, EscapeClause::Valid);
    (clause, clause_end)
}

pub(super) fn continuations(
    tokens: &[TokenWithSpan],
    mut at: usize,
) -> impl Iterator<Item = (usize, &str)> + '_ {
    std::iter::from_fn(move || {
        let mut gap = ContinuationGap::default();
        while let Some(Token::Whitespace(ws)) = tokens.get(at).map(|token| &token.token) {
            gap.push(ws);
            at += 1;
        }
        match tokens.get(at).map(|token| &token.token) {
            Some(Token::SingleQuotedString(value)) if gap.joins() => {
                let index = at;
                at += 1;
                Some((index, value.as_str()))
            }
            _ => None,
        }
    })
}

pub(in crate::parse) fn escape_token(token: &Token) -> Option<char> {
    match token {
        Token::SingleQuotedString(value) | Token::EscapedStringLiteral(value) => escape_char(value),
        Token::DollarQuotedString(value) => escape_char(&value.value),
        _ => None,
    }
}

pub(in crate::parse) fn escape_char(value: &str) -> Option<char> {
    let escape = value.chars().next()?;
    (value.len() == 1
        && !escape.is_ascii_hexdigit()
        && !escape.is_whitespace()
        && !matches!(escape, '+' | '\'' | '"'))
    .then_some(escape)
}

pub(super) fn decode(value: &str, escape: char, double_quotes: bool) -> Option<String> {
    decode_with_positions(value, escape, double_quotes, |_, _| {})
}

pub(super) fn decode_with_positions(
    value: &str,
    escape: char,
    double_quotes: bool,
    mut emit: impl FnMut(usize, char),
) -> Option<String> {
    let mut output = String::new();
    let mut chars = value.char_indices().peekable();
    while let Some((at, character)) = chars.next() {
        let scalar = match character {
            '\'' if double_quotes && consume(&mut chars, '\'') => '\'',
            character if character == escape => decode_escape(&mut chars, escape)?,
            character => character,
        };
        emit(at, scalar);
        output.push(scalar);
    }
    Some(output)
}

fn decode_escape(chars: &mut Peekable<CharIndices<'_>>, escape: char) -> Option<char> {
    if consume(chars, escape) {
        return Some(escape);
    }
    let scalar = codepoint(chars)?;
    if !(0xD800..=0xDBFF).contains(&scalar) {
        return char::from_u32(scalar);
    }
    consume(chars, escape).then_some(())?;
    let low = codepoint(chars)?;
    (0xDC00..=0xDFFF).contains(&low).then_some(())?;
    char::from_u32(0x10000 + ((scalar - 0xD800) << 10) + (low - 0xDC00))
}

fn consume(chars: &mut Peekable<CharIndices<'_>>, expected: char) -> bool {
    chars
        .next_if(|(_, character)| *character == expected)
        .is_some()
}

fn codepoint(chars: &mut Peekable<CharIndices<'_>>) -> Option<u32> {
    let digits = if consume(chars, '+') { 6 } else { 4 };
    let codepoint = chars
        .take(digits)
        .map(|(_, character)| character)
        .collect::<String>();
    (codepoint.len() == digits && codepoint.chars().all(|digit| digit.is_ascii_hexdigit()))
        .then(|| u32::from_str_radix(&codepoint, 16).ok())
        .flatten()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
