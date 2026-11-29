//! Validate a complete PL/pgSQL routine wrapper before clearing its parse marker.
use super::{word, TokenWithSpan};
use sqlparser::ast::{CreateFunction, DataType, FunctionReturnType, Statement};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::Token;

pub(super) fn routine(code: &[&TokenWithSpan]) -> Option<CreateFunction> {
    let kind = if code.get(1).is_some_and(|token| word(token, "OR"))
        && code.get(2).is_some_and(|token| word(token, "REPLACE"))
    {
        3
    } else {
        1
    };
    // The parser below validates CREATE, the complete header/body, and EOF.
    // Only the unsupported PROCEDURE keyword is normalized for this proof.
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
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(tokens);
    let Statement::CreateFunction(function) = parser.parse_statement().ok()? else {
        return None;
    };
    (parser.peek_token().token == Token::EOF).then_some(function)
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
