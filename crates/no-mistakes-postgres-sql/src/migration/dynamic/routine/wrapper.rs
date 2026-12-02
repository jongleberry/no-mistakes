//! Validate a complete PL/pgSQL routine wrapper before clearing its parse marker.
use super::{word, TokenWithSpan};
use sqlparser::ast::{CreateFunction, DataType, FunctionReturnType, Statement};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::Token;
use std::collections::BTreeSet;

pub(super) fn routine(
    code: &[&TokenWithSpan],
    start: usize,
    body: &super::super::literal::DecodedString,
) -> Option<CreateFunction> {
    let kind = if code.get(1).is_some_and(|token| word(token, "OR"))
        && code.get(2).is_some_and(|token| word(token, "REPLACE"))
    {
        3
    } else {
        1
    };
    // The parser below validates CREATE, the complete header/body, and EOF.
    // PROCEDURE is normalized so the library can validate the same routine body.
    let mut tokens: Vec<_> = code.iter().map(|token| (*token).clone()).collect();
    if let Some(TokenWithSpan {
        token: Token::Word(procedure),
        ..
    }) = tokens.get_mut(kind)
    {
        if procedure.quote_style.is_none() && procedure.value.eq_ignore_ascii_case("PROCEDURE") {
            procedure.value = "FUNCTION".to_owned();
            procedure.keyword = Keyword::FUNCTION;
        }
    }
    if body.token_count > 1
        && matches!(
            tokens.get(start)?.token,
            Token::SingleQuotedString(_)
                | Token::EscapedStringLiteral(_)
                | Token::UnicodeStringLiteral(_)
        )
    {
        tokens[start].token = Token::SingleQuotedString(body.sql.clone());
        tokens.drain(start + 1..start + body.token_count);
    }
    parse_with_header_options(tokens)
}

fn parse_with_header_options(mut tokens: Vec<TokenWithSpan>) -> Option<CreateFunction> {
    let mut seen = BTreeSet::new();
    loop {
        let mut parser =
            Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(tokens.clone());
        let Statement::CreateFunction(function) = parser.parse_statement().ok()? else {
            return None;
        };
        let next = parser.next_token();
        if next.token == Token::EOF {
            return Some(function);
        }
        if let Token::Word(option) = &next.token {
            let kind = match option.keyword {
                Keyword::NOT => Keyword::LEAKPROOF,
                kind => kind,
            };
            if !seen.insert(kind) {
                return None;
            }
        }
        if header_keyword(&next, "COST") || header_keyword(&next, "ROWS") {
            let mut value = parser.next_token();
            if matches!(value.token, Token::Plus | Token::Minus) {
                value = parser.next_token();
            }
            if !matches!(value.token, Token::Number(_, false)) {
                return None;
            }
        } else if header_keyword(&next, "SUPPORT") {
            let name = parser.parse_object_name(false).ok()?;
            if !name.0.iter().all(|part| {
                part.as_ident()
                    .is_some_and(|ident| matches!(ident.quote_style, None | Some('"')))
            }) {
                return None;
            }
        } else if header_keyword(&next, "NOT") && header_keyword(&parser.peek_token(), "LEAKPROOF")
        {
            parser.next_token();
        } else if !(header_keyword(&next, "LEAKPROOF")
            || header_keyword(&next, "EXTERNAL")
                && header_keyword(&parser.peek_token(), "SECURITY"))
        {
            return None;
        }
        let after = parser.peek_token();
        let position = |token: &TokenWithSpan| (token.span.start.line, token.span.start.column);
        let start = position(&next);
        let end = (after.token != Token::EOF).then(|| position(&after));
        tokens.retain(|token| {
            let at = position(token);
            at < start || end.is_some_and(|end| at >= end)
        });
    }
}

fn header_keyword(token: &TokenWithSpan, expected: &str) -> bool {
    matches!(&token.token, Token::Word(word) if word.quote_style.is_none()) && word(token, expected)
}

pub(super) fn returns_trigger(function: &CreateFunction) -> bool {
    match &function.return_type {
        Some(FunctionReturnType::DataType(DataType::Trigger)) => true,
        Some(FunctionReturnType::DataType(DataType::Custom(name, _))) => matches!(
            crate::idents::object_name_identity(name).as_str(),
            "trigger" | "pg_catalog.trigger"
        ),
        _ => false,
    }
}

pub(super) fn complete_body_suffix(code: &[&TokenWithSpan], start: usize, sql: &str) -> bool {
    let end = if code.len() >= start + 3
        && word(code[code.len() - 2], "LANGUAGE")
        && crate::parse::is_plpgsql_language(&code[code.len() - 1].token)
    {
        code.len() - 2
    } else {
        code.len()
    };
    super::super::literal::string_expression(&code[start..end], Some(sql)).is_some()
}
