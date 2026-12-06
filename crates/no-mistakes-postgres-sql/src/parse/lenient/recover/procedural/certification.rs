use super::word;
use crate::erased_visit::VisitErased;
use crate::fx::FxHashSet;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;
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
    let produced_calls = collected_calls(&produced);
    let recovered_sites: FxHashSet<(usize, usize)> = produced_calls
        .iter()
        .map(|call| (call.line, call.column))
        .collect();
    let (omitted_safe, omitted_set_config) = omitted_queries_status(&tokens, &recovered_sites);
    let has_set_config = omitted_set_config || produced_calls.iter().any(is_set_config);
    let all_projected = produced
        .iter()
        .all(|item| item.function_projection && item.recovery_failure.is_none());
    let relation_free = recognized && !has_set_config && all_projected && omitted_safe;
    (produced, (recognized && !has_set_config, relation_free))
}

fn is_set_config(call: &crate::SqlFunctionCallFact) -> bool {
    let parts = &call.name_parts;
    let is_name = |s: &String| s.eq_ignore_ascii_case("set_config");
    let is_catalog = |s: &String| s.eq_ignore_ascii_case("pg_catalog");
    match parts.as_slice() {
        [name] => is_name(name),
        [schema, name] | [_, schema, name] => is_catalog(schema) && is_name(name),
        _ => false,
    }
}

fn collected_calls(produced: &[LocatedStatement]) -> Vec<crate::SqlFunctionCallFact> {
    let mut calls = Vec::new();
    for item in produced {
        calls.extend(item.recovered_functions.iter().cloned());
        if item.function_projection {
            crate::function_calls::collect_projected(
                &item.statement,
                &mut calls,
                item.synthetic_select,
            );
        }
    }
    calls
}

fn expression_projection(tokens: &[TokenWithSpan]) -> Option<LocatedStatement> {
    if !tokens.iter().any(|item| {
        [
            "RAISE", "ASSERT", "WHILE", "DECLARE", "CASE", "WHEN", "FOR", "FOREACH", "EXIT",
            "CONTINUE", "OPEN", "FETCH", "MOVE",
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
fn omitted_queries_status(
    tokens: &[TokenWithSpan],
    recovered_sites: &FxHashSet<(usize, usize)>,
) -> (bool, bool) {
    let code: Vec<_> = tokens
        .iter()
        .filter(|item| !matches!(item.token, Token::Whitespace(_)))
        .collect();
    let (mut safe, mut has_set_config) = (true, false);
    let mut at = 1;
    while at < code.len() {
        let previous = &code[at - 1].token;
        let token = &code[at].token;
        let set_op = |t: &Token| word(t, "UNION") || word(t, "INTERSECT") || word(t, "EXCEPT");
        let query_start = matches!(previous, Token::LParen)
            || ["FOR", "IS", "IN"].iter().any(|name| word(previous, name))
            || set_op(previous)
            || (at >= 2
                && (word(previous, "ALL") || word(previous, "DISTINCT"))
                && set_op(&code[at - 2].token));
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
        let (query_safe, query_set_config) = parsed_located_statement(&code[at..end])
            .map_or((false, false), |statement| {
                omitted_query_safety(statement, recovered_sites)
            });
        safe &= query_safe;
        has_set_config |= query_set_config;
        at = end;
    }
    (safe, has_set_config)
}

fn parsed_located_statement(code: &[&TokenWithSpan]) -> Option<sqlparser::ast::Statement> {
    if code.iter().any(|item| super::ranges::marker(&item.token)) {
        return None;
    }
    let mut tokens: Vec<_> = code.iter().map(|item| (*item).clone()).collect();
    super::super::query_locks::rewrite_located(&mut tokens);
    super::super::between::normalize_symmetric(&mut tokens).then_some(())?;
    super::super::select_into::normalize(&mut tokens).then_some(())?;
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(tokens);
    let statement = parser.parse_statement().ok()?;
    (parser.peek_token().token == Token::EOF).then_some(statement)
}

fn omitted_query_safety(
    statement: sqlparser::ast::Statement,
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

fn query_end(query: &[&TokenWithSpan]) -> usize {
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
            token => depth == 0 && word(token, "LOOP"),
        })
        .unwrap_or(query.len())
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
