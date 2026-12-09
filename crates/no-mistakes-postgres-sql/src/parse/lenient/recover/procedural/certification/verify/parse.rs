use super::super::super::super::super::source::RelationRead;
use super::super::is_set_config;
use crate::erased_visit::VisitErased;
use crate::fx::FxHashSet;
use sqlparser::ast::Statement;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan, Word};

use super::super::super::word;

pub(super) fn parsed_perform(code: &[&TokenWithSpan]) -> Option<Statement> {
    let first = code.first()?;
    let select = TokenWithSpan::new(
        Token::Word(Word {
            value: "SELECT".into(),
            quote_style: None,
            keyword: Keyword::SELECT,
        }),
        first.span,
    );
    let mut with_select = Vec::with_capacity(code.len() + 1);
    with_select.push(&select);
    with_select.extend_from_slice(code);
    let statement = parsed_located_statement(&with_select)?;
    matches!(
        &statement,
        Statement::Query(query)
            if !matches!(
                query.body.as_ref(),
                sqlparser::ast::SetExpr::Select(s) if s.projection.is_empty()
            )
    )
    .then_some(statement)
}

pub(super) fn parsed_located_statement(code: &[&TokenWithSpan]) -> Option<Statement> {
    if code
        .iter()
        .any(|item| super::super::super::ranges::marker(&item.token))
    {
        return None;
    }
    let mut tokens: Vec<_> = code.iter().map(|item| (*item).clone()).collect();
    super::super::super::super::query_locks::rewrite_located(&mut tokens);
    super::super::super::super::between::normalize_symmetric(&mut tokens).then_some(())?;
    super::super::super::super::select_into::normalize(&mut tokens).then_some(())?;
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(tokens);
    let statement = parser.parse_statement().ok()?;
    (parser.peek_token().token == Token::EOF).then_some(statement)
}

pub(super) fn omitted_query_safety(
    statement: Statement,
    recovered_sites: &FxHashSet<(usize, usize)>,
) -> (bool, bool) {
    let relation_safe = statement
        .visit_erased(&mut RelationRead::default())
        .is_continue();
    let mut calls = Vec::new();
    crate::function_calls::collect(&statement, &mut calls);
    let set_config = calls.iter().any(is_set_config);
    let unrecovered_calls = calls
        .iter()
        .any(|call| !recovered_sites.contains(&(call.line, call.column)));
    (relation_safe && !unrecovered_calls, set_config)
}

pub(super) fn query_end(query: &[&TokenWithSpan], loop_header: bool) -> usize {
    let mut depth = 0;
    query
        .iter()
        .position(|item| match &item.token {
            Token::LParen => {
                depth += 1;
                false
            }
            Token::RParen if depth > 0 => {
                depth -= 1;
                false
            }
            Token::RParen | Token::SemiColon => true,
            token => loop_header && depth == 0 && word(token, "LOOP"),
        })
        .unwrap_or(query.len())
}
