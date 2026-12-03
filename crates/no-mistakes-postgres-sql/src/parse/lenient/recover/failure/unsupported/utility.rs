//! Complete utility statements which do not contribute schema facts.
use super::cursor::Cursor;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, TokenWithSpan, Whitespace};
use std::borrow::Cow;
mod create;
pub(crate) use create::extension_has_version;
mod declaration;
mod maintenance;
mod privileges;
mod session;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "utility/tests.rs"]
mod tests;
mod transfer;

pub(super) fn valid(original: &[TokenWithSpan]) -> bool {
    let code = code_tokens(original);
    let tokens: Vec<_> = code.iter().map(Cow::as_ref).collect();
    [
        maintenance::valid,
        create::valid,
        declaration::valid,
        privileges::valid,
        session::valid,
        transfer::valid,
    ]
    .into_iter()
    .any(|check| {
        let mut cursor = Cursor {
            tokens: &tokens,
            at: 0,
        };
        check(&mut cursor) && cursor.at == tokens.len()
    })
}

pub(in super::super::super) fn quiet(original: &[TokenWithSpan]) -> bool {
    let Some(Token::Word(head)) = original
        .iter()
        .map(|item| &item.token)
        .find(|token| !matches!(token, Token::Whitespace(_)))
    else {
        return false;
    };
    if head.quote_style.is_some() || !matches!(head.keyword, Keyword::VACUUM | Keyword::SET) {
        return false;
    }
    let code = code_tokens(original);
    let tokens: Vec<_> = code.iter().map(Cow::as_ref).collect();
    let mut cursor = Cursor {
        tokens: &tokens,
        at: 0,
    };
    let matched = if head.keyword == Keyword::VACUUM {
        maintenance::valid(&mut cursor)
    } else {
        cursor.word("SET") && session::quiet(&mut cursor)
    };
    matched && cursor.at == tokens.len()
}

fn code_tokens(original: &[TokenWithSpan]) -> Vec<Cow<'_, Token>> {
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
        if saw_newline && !saw_block_comment {
            if let (Some(prior), Token::SingleQuotedString(next)) = (code.last_mut(), &item.token) {
                if let Token::SingleQuotedString(text) = prior.as_ref() {
                    *prior = Cow::Owned(Token::SingleQuotedString(format!("{text}{next}")));
                    saw_newline = false;
                    saw_block_comment = false;
                    continue;
                }
            }
        }
        code.push(Cow::Borrowed(&item.token));
        saw_newline = false;
        saw_block_comment = false;
    }
    code
}

fn token(cursor: &mut Cursor<'_>, expected: Token) -> bool {
    if cursor
        .tokens
        .get(cursor.at)
        .is_some_and(|value| **value == expected)
    {
        cursor.at += 1;
        true
    } else {
        false
    }
}

fn number(cursor: &mut Cursor<'_>, signed: bool) -> bool {
    let start = cursor.at;
    if signed && !token(cursor, Token::Minus) {
        token(cursor, Token::Plus);
    }
    if matches!(cursor.tokens.get(cursor.at), Some(Token::Number(value, false))
        if !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()))
    {
        cursor.at += 1;
        true
    } else {
        cursor.at = start;
        false
    }
}

fn boolean(cursor: &mut Cursor<'_>) -> bool {
    if ["TRUE", "FALSE", "ON", "OFF"]
        .iter()
        .any(|value| cursor.word(value))
    {
        return true;
    }
    let start = cursor.at;
    let negative = token(cursor, Token::Minus);
    if !negative {
        token(cursor, Token::Plus);
    }
    if matches!(
        cursor.tokens.get(cursor.at),
        Some(Token::Number(value, false))
            if value == "0" || (!negative && value == "1")
    ) {
        cursor.at += 1;
        true
    } else {
        cursor.at = start;
        false
    }
}

fn string(cursor: &mut Cursor<'_>) -> bool {
    take_string(cursor).is_some()
}

fn take_string<'a>(cursor: &mut Cursor<'a>) -> Option<&'a str> {
    let start = cursor.at;
    let token = *cursor.tokens.get(start)?;
    let value = string_value(token)?;
    cursor.at += 1;
    if matches!(token, Token::UnicodeStringLiteral(_)) && cursor.word("UESCAPE") {
        let valid = matches!(cursor.tokens.get(cursor.at), Some(Token::SingleQuotedString(text))
            if valid_unicode_escape(text));
        if !valid {
            cursor.at = start;
            return None;
        }
        cursor.at += 1;
    }
    Some(value)
}

fn valid_unicode_escape(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|character| {
        !character.is_ascii_hexdigit()
            && !character.is_whitespace()
            && !matches!(character, '+' | '\'' | '"')
    }) && chars.next().is_none()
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

fn columns(cursor: &mut Cursor<'_>) -> bool {
    token(cursor, Token::LParen) && cursor.identifiers() && token(cursor, Token::RParen)
}

fn expression(tokens: &[&Token]) -> bool {
    let input = tokens.iter().map(|token| (*token).clone()).collect();
    let mut parser = sqlparser::parser::Parser::new(&sqlparser::dialect::PostgreSqlDialect {})
        .with_tokens(input);
    parser
        .parse_expr()
        .is_ok_and(|expr| super::query::valid_ast(&expr))
        && parser.peek_token().token == Token::EOF
}
