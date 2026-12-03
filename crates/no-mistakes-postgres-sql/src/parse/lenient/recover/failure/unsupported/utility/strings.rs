use super::Cursor;
use crate::parse::unicode_decode::escape_char;
use sqlparser::tokenizer::{Token, TokenWithSpan, Whitespace};
use std::borrow::Cow;

pub(super) fn code_tokens(original: &[TokenWithSpan]) -> Option<Vec<Cow<'_, Token>>> {
    let mut code: Vec<Cow<'_, Token>> = Vec::new();
    let mut saw_newline = false;
    let mut saw_block_comment = false;
    for item in original {
        if let Token::Whitespace(ws) = &item.token {
            match ws {
                Whitespace::Newline | Whitespace::SingleLineComment { .. } => saw_newline = true,
                Whitespace::MultiLineComment(_) => saw_block_comment = true,
                Whitespace::Space | Whitespace::Tab => {}
            }
            continue;
        }
        if saw_newline && !saw_block_comment && append_continuation(&item.token, &mut code)? {
            saw_newline = false;
            saw_block_comment = false;
            continue;
        }
        code.push(Cow::Borrowed(&item.token));
        saw_newline = false;
        saw_block_comment = false;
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
    string_mut(prior)?.push_str(&appended);
    Some(true)
}

fn string_mut<'a>(token: &'a mut Cow<'_, Token>) -> Option<&'a mut String> {
    if !matches!(
        token.as_ref(),
        Token::SingleQuotedString(_) | Token::EscapedStringLiteral(_)
    ) {
        return None;
    }
    match token.to_mut() {
        Token::SingleQuotedString(text) | Token::EscapedStringLiteral(text) => Some(text),
        _ => None,
    }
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
        let valid = matches!(
            cursor.tokens.get(cursor.at),
            Some(Token::SingleQuotedString(text)) if escape_char(text).is_some()
        );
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
