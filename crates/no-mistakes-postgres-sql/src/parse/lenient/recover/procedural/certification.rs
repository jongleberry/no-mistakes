use super::{commands, word};
use crate::erased_visit::VisitErased;
use sqlparser::tokenizer::{Token, TokenWithSpan};

use super::super::super::source::RelationRead;
use super::super::LocatedStatement;

pub(in super::super) fn classify_do_body(
    tokens: &[TokenWithSpan],
    lexed: bool,
    produced: &[LocatedStatement],
) -> (bool, bool) {
    let recognized = lexed
        && (super::complete_wrapper(tokens)
            || produced.iter().any(|item| item.recovery_failure.is_some()));
    let relation_free = recognized
        && produced
            .iter()
            .all(|item| item.function_projection && item.recovery_failure.is_none())
        && omitted_queries_are_relation_free(tokens);
    (recognized, relation_free)
}

// Control recovery can discard SQL nested inside expressions or cursor and loop headers.
fn omitted_queries_are_relation_free(tokens: &[TokenWithSpan]) -> bool {
    let code: Vec<_> = tokens
        .iter()
        .map(|item| &item.token)
        .filter(|token| !matches!(token, Token::Whitespace(_)))
        .collect();
    let mut at = 1;
    while at < code.len() {
        let previous = code[at - 1];
        let token = code[at];
        let query_start = matches!(previous, Token::LParen)
            || ["FOR", "IS", "IN"].iter().any(|name| word(previous, name));
        if query_start && word(token, "TABLE")
            || (word(previous, "FOR") || word(previous, "IN")) && word(token, "EXECUTE")
        {
            return false;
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
        if !commands::parsed_statement(&code[at..end])
            .is_some_and(|statement| statement.visit_erased(&mut RelationRead).is_continue())
        {
            return false;
        }
        at = end;
    }
    true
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
