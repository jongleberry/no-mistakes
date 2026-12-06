use super::{commands, word};
use crate::erased_visit::VisitErased;
use sqlparser::tokenizer::{Token, TokenWithSpan};

use super::super::super::source::RelationRead;
use super::super::LocatedStatement;

pub(in super::super) fn recover_do_body(sql: &str) -> (Vec<LocatedStatement>, (bool, bool)) {
    let tokens = crate::parse::unicode::tokenize_escape_continuations(sql, false);
    let lexed = !sql.trim().is_empty() && !tokens.is_empty();
    let mut produced = super::filter_body(
        super::super::super::parse_with_sources(sql, true, false, true),
        !lexed,
    );
    let recognized = lexed
        && (super::complete_wrapper(&tokens)
            || produced.iter().any(|item| item.recovery_failure.is_some()));
    if let Some(projection) = expression_projection(&tokens) {
        produced.push(projection);
    }
    let (omitted_safe, omitted_set_config) = omitted_queries_status(&tokens);
    let has_set_config = omitted_set_config || produced.iter().any(calls_set_config);
    let all_projected = produced
        .iter()
        .all(|item| item.function_projection && item.recovery_failure.is_none());
    let relation_free = recognized && !has_set_config && all_projected && omitted_safe;
    (produced, (recognized && !has_set_config, relation_free))
}

fn is_set_config(call: &crate::SqlFunctionCallFact) -> bool {
    call.name_parts
        .last()
        .is_some_and(|name| name.eq_ignore_ascii_case("set_config"))
}

fn calls_set_config(item: &LocatedStatement) -> bool {
    if item.recovered_functions.iter().any(is_set_config) {
        return true;
    }
    if !item.function_projection {
        return false;
    }
    let mut calls = Vec::new();
    crate::function_calls::collect_projected(&item.statement, &mut calls, item.synthetic_select);
    calls.iter().any(is_set_config)
}

fn expression_projection(tokens: &[TokenWithSpan]) -> Option<LocatedStatement> {
    if !tokens.iter().any(|item| {
        [
            "RAISE", "ASSERT", "WHILE", "DECLARE", "CASE", "WHEN", "FOR", "FOREACH", "EXIT",
            "CONTINUE", "OPEN",
        ]
        .iter()
        .any(|name| word(&item.token, name))
            || matches!(item.token, Token::Assignment | Token::Eq)
    }) {
        return None;
    }
    let mut state = super::BodyState::default();
    let mut functions = Vec::new();
    for chunk in super::super::super::chunks::located_chunks(tokens) {
        for expression in super::lock_values::projected_values(chunk, &mut state) {
            crate::function_calls::collect_expression(&expression, &mut functions, None, false);
        }
    }
    (!functions.is_empty()).then(|| {
        use sqlparser::ast::{DiscardObject, Statement};
        let mut projected = LocatedStatement::functions(
            Statement::Discard {
                object_type: DiscardObject::ALL,
            },
            false,
        );
        projected.recovered_functions = functions;
        projected
    })
}

// Control recovery can discard SQL nested inside expressions or cursor and loop headers.
fn omitted_queries_status(tokens: &[TokenWithSpan]) -> (bool, bool) {
    let code: Vec<_> = tokens
        .iter()
        .map(|item| &item.token)
        .filter(|token| !matches!(token, Token::Whitespace(_)))
        .collect();
    let (mut safe, mut has_set_config) = (true, false);
    let mut at = 1;
    while at < code.len() {
        let previous = code[at - 1];
        let token = code[at];
        let query_start = matches!(previous, Token::LParen)
            || ["FOR", "IS", "IN"].iter().any(|name| word(previous, name));
        if word(previous, "EXECUTE") && word(token, "format")
            || word(previous, "PERFORM") && word(token, "FROM")
            || query_start && word(token, "TABLE")
            || (word(previous, "FOR") || word(previous, "IN")) && word(token, "EXECUTE")
        {
            safe = false;
            at += 1;
            continue;
        }
        if !query_start
            || ![
                "SELECT", "WITH", "VALUES", "INSERT", "UPDATE", "DELETE", "MERGE",
            ]
            .iter()
            .any(|name| word(token, name))
        {
            at += 1;
            continue;
        }
        let end = at + query_end(&code[at..]);
        let (query_safe, query_set_config) =
            commands::parsed_statement(&code[at..end]).map_or((false, false), omitted_query_safety);
        safe &= query_safe;
        has_set_config |= query_set_config;
        at = end;
    }
    (safe, has_set_config)
}

fn omitted_query_safety(statement: sqlparser::ast::Statement) -> (bool, bool) {
    let relation_safe = statement.visit_erased(&mut RelationRead).is_continue();
    let mut calls = Vec::new();
    crate::function_calls::collect(&statement, &mut calls);
    let set_config = calls.iter().any(is_set_config);
    let advisory = calls
        .iter()
        .any(crate::SqlFunctionCallFact::is_builtin_advisory_acquisition);
    (relation_safe && !set_config && !advisory, set_config)
}

fn query_end(query: &[&Token]) -> usize {
    let mut depth = 0;
    query
        .iter()
        .position(|token| match token {
            Token::LParen => {
                depth += 1;
                false
            }
            Token::RParen if depth > 0 => {
                depth -= 1;
                false
            }
            Token::RParen | Token::SemiColon => true,
            token => depth == 0 && word(token, "LOOP"),
        })
        .unwrap_or(query.len())
}
