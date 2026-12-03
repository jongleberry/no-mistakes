use super::Cursor;
use crate::parse::unicode_decode::{escape_after, escape_char, EscapeClause};
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, TokenWithSpan, Whitespace};
use std::borrow::Cow;

pub(super) fn code_tokens(original: &[TokenWithSpan]) -> Option<Vec<Cow<'_, Token>>> {
    let mut code: Vec<Cow<'_, Token>> = Vec::new();
    let mut saw_newline = false;
    let mut saw_block_comment = false;
    let mut unicode_escape = None;
    for (index, item) in original.iter().enumerate() {
        if let Token::Whitespace(ws) = &item.token {
            match ws {
                Whitespace::Newline | Whitespace::SingleLineComment { .. } => saw_newline = true,
                Whitespace::MultiLineComment(_) => saw_block_comment = true,
                Whitespace::Space | Whitespace::Tab => {}
            }
            continue;
        }
        if saw_newline
            && !saw_block_comment
            && append_continuation(original, index, &item.token, &mut code, &mut unicode_escape)?
        {
            saw_newline = false;
            saw_block_comment = false;
            continue;
        }
        unicode_escape = None;
        code.push(Cow::Borrowed(&item.token));
        saw_newline = false;
        saw_block_comment = false;
    }
    Some(code)
}

fn append_continuation(
    original: &[TokenWithSpan],
    index: usize,
    token: &Token,
    code: &mut [Cow<'_, Token>],
    unicode_escape: &mut Option<char>,
) -> Option<bool> {
    let Token::SingleQuotedString(next) = token else {
        return Some(false);
    };
    if is_uescape_delimiter(code) {
        return Some(false);
    }
    let Some(prior) = code.last_mut() else {
        return Some(false);
    };
    let appended = match prior.as_ref() {
        Token::SingleQuotedString(_) => Cow::Borrowed(next.as_str()),
        Token::EscapedStringLiteral(_) => {
            Cow::Owned(crate::source::adjacent_strings::escape::decode(next)?)
        }
        Token::UnicodeStringLiteral(_) => {
            let escape = match *unicode_escape {
                Some(escape) => escape,
                None => {
                    let resolved = match escape_after(original, index + 1) {
                        EscapeClause::Valid(escape) => escape,
                        EscapeClause::Absent => '\\',
                        EscapeClause::Malformed => return None,
                    };
                    *unicode_escape = Some(resolved);
                    resolved
                }
            };
            Cow::Owned(crate::parse::unicode::decode_unicode_segment(next, escape)?)
        }
        _ => return Some(false),
    };
    string_mut(prior)?.push_str(&appended);
    Some(true)
}

fn is_uescape_delimiter(code: &[Cow<'_, Token>]) -> bool {
    code.len() >= 2
        && matches!(
            code.last().map(Cow::as_ref),
            Some(Token::SingleQuotedString(_))
        )
        && matches!(
            code[code.len() - 2].as_ref(),
            Token::Word(word) if word.quote_style.is_none() && word.keyword == Keyword::UESCAPE
        )
}

fn string_mut<'a>(token: &'a mut Cow<'_, Token>) -> Option<&'a mut String> {
    if !matches!(
        token.as_ref(),
        Token::SingleQuotedString(_)
            | Token::EscapedStringLiteral(_)
            | Token::UnicodeStringLiteral(_)
    ) {
        return None;
    }
    match token.to_mut() {
        Token::SingleQuotedString(text)
        | Token::EscapedStringLiteral(text)
        | Token::UnicodeStringLiteral(text) => Some(text),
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
