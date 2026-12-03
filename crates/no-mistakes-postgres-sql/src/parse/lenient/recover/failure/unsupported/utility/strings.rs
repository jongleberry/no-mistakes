use super::Cursor;
use crate::parse::unicode_decode::escape_token;
use crate::source::adjacent_strings::ContinuationGap;
use sqlparser::tokenizer::{Token, TokenWithSpan};
use std::borrow::Cow;

pub(super) fn code_tokens(original: &[TokenWithSpan]) -> Option<Vec<Cow<'_, Token>>> {
    let mut code: Vec<Cow<'_, Token>> = Vec::new();
    let mut gap = ContinuationGap::default();
    for item in original {
        if let Token::Whitespace(ws) = &item.token {
            gap.push(ws);
            continue;
        }
        if gap.joins() && append_continuation(&item.token, &mut code)? {
            gap = ContinuationGap::default();
            continue;
        }
        code.push(Cow::Borrowed(&item.token));
        gap = ContinuationGap::default();
    }
    Some(code)
}

fn append_continuation(token: &Token, code: &mut [Cow<'_, Token>]) -> Option<bool> {
    let Token::SingleQuotedString(next) = token else {
        return Some(false);
    };
    let Some(prior) = code.last_mut() else {
        return Some(false);
    };
    let appended = match prior.as_ref() {
        Token::SingleQuotedString(_) => Cow::Borrowed(next.as_str()),
        Token::EscapedStringLiteral(_) => {
            Cow::Owned(crate::source::adjacent_strings::escape::decode(next)?)
        }
        _ => return Some(false),
    };
    if let Token::SingleQuotedString(text) | Token::EscapedStringLiteral(text) = prior.to_mut() {
        text.push_str(&appended);
    }
    Some(true)
}

pub(super) fn string(cursor: &mut Cursor<'_>) -> bool {
    take_string(cursor).is_some()
}

pub(super) fn take_string<'a>(cursor: &mut Cursor<'a>) -> Option<&'a str> {
    let start = cursor.at;
    let token = *cursor.tokens.get(start)?;
    let value = string_value(token)?;
    cursor.at += 1;
    if matches!(token, Token::UnicodeStringLiteral(_)) && cursor.word("UESCAPE") {
        let valid = cursor
            .tokens
            .get(cursor.at)
            .and_then(|token| escape_token(token))
            .is_some();
        if !valid {
            cursor.at = start;
            return None;
        }
        cursor.at += 1;
    }
    Some(value)
}

fn string_value(token: &Token) -> Option<&str> {
    match token {
        Token::SingleQuotedString(value)
        | Token::EscapedStringLiteral(value)
        | Token::UnicodeStringLiteral(value) => Some(value),
        Token::DollarQuotedString(value) => Some(&value.value),
        _ => None,
    }
}
