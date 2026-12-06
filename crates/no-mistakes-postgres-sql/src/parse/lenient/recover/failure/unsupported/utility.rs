//! Complete utility statements which do not contribute schema facts.
use super::cursor::Cursor;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, TokenWithSpan};
use std::borrow::Cow;
mod create;
pub(crate) use create::extension_has_version;
mod declaration;
mod maintenance;
mod privileges;
mod session;
mod strings;
use strings::{code_tokens, string, take_string};
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "utility/tests.rs"]
mod tests;
mod transfer;

pub(super) fn valid(original: &[TokenWithSpan]) -> bool {
    let Some(code) = code_tokens(original) else {
        return false;
    };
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

pub(in crate::parse::lenient) fn quiet(original: &[TokenWithSpan]) -> bool {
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
    let Some(code) = code_tokens(original) else {
        return false;
    };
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

fn quoted_match(cursor: &mut Cursor<'_>, accept: impl Fn(&str) -> bool) -> bool {
    let start = cursor.at;
    let matched = option_string(cursor).is_some_and(accept);
    if !matched {
        cursor.at = start;
    }
    matched
}

fn option_string<'a>(cursor: &mut Cursor<'a>) -> Option<&'a str> {
    if let Some(Token::Word(word)) = cursor.tokens.get(cursor.at) {
        if word.quote_style == Some('"') && !word.value.is_empty() {
            cursor.at += 1;
            return Some(word.value.as_str());
        }
    }
    take_string(cursor)
}

fn quoted_bool(value: &str) -> bool {
    let trimmed = value.trim_matches(|ch: char| ch.is_ascii_whitespace() || ch == '\x0b');
    let Some(first) = trimmed.as_bytes().first().map(u8::to_ascii_lowercase) else {
        return false;
    };
    let lower = trimmed.to_ascii_lowercase();
    match first {
        b't' => "true".starts_with(&lower),
        b'f' => "false".starts_with(&lower),
        b'y' => "yes".starts_with(&lower),
        b'n' => "no".starts_with(&lower),
        b'o' => lower.len() >= 2 && ("on".starts_with(&lower) || "off".starts_with(&lower)),
        b'1' | b'0' => lower.len() == 1,
        _ => false,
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
