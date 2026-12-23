//! Fallbacks that still read a failed chunk as one complete statement.
use super::LocatedStatement;
use sqlparser::ast::{CreateFunctionBody, CreateProcedureBody, Statement};
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan, Whitespace};

pub(super) fn recover(
    tokens: &[TokenWithSpan],
    allow_concurrent_detach: bool,
) -> Option<Vec<LocatedStatement>> {
    if let Some((statement, functions, arbiter)) = crate::source::recover_conflict_calls(tokens) {
        let mut located = LocatedStatement::plain(statement);
        located.complete = true;
        located.recovered_functions = functions;
        located.policy_arbiter = arbiter;
        return Some(vec![located]);
    }
    atomic_procedure(tokens)
        .map(|statement| super::partition::parsed(statement, allow_concurrent_detach))
}

/// A `CREATE PROCEDURE … BEGIN ATOMIC` whose `OR REPLACE`, `SECURITY`, or `SET`
/// header sqlparser only reads in its function grammar. The declaration runs
/// nothing, so it must not be recovered as the statements in its body.
fn atomic_procedure(tokens: &[TokenWithSpan]) -> Option<Statement> {
    let code: Vec<_> = (0..tokens.len())
        .filter(|at| !matches!(tokens[*at].token, Token::Whitespace(_)))
        .take(4)
        .collect();
    let word = |at: usize, value: &str| {
        matches!(code.get(at).map(|at| &tokens[*at].token), Some(Token::Word(word))
            if word.quote_style.is_none() && word.value.eq_ignore_ascii_case(value))
    };
    let kind = if word(1, "OR") && word(2, "REPLACE") {
        3
    } else {
        1
    };
    if !(word(0, "CREATE") && word(kind, "PROCEDURE")) {
        return None;
    }
    let mut function = tokens.to_vec();
    function[code[kind]].token = Token::make_keyword("FUNCTION");
    if kind == 3 {
        // Parsed for validation only; `OR REPLACE` changes no fact.
        for at in &code[1..3] {
            function[*at].token = Token::Whitespace(Whitespace::Space);
        }
    }
    crate::source::conceal_nested_body_keywords(&mut function);
    let mut parser =
        Parser::new(crate::source::dialect_for(&function)).with_tokens_with_locations(function);
    let Ok(Statement::CreateFunction(function)) = parser.parse_statement() else {
        return None;
    };
    // Clauses only a function may carry leave the procedure invalid.
    let procedural = function.return_type.is_none()
        && function.behavior.is_none()
        && function.called_on_null.is_none()
        && function.parallel.is_none();
    let Some(CreateFunctionBody::BeginAtomic(body)) = function.function_body else {
        return None;
    };
    (procedural && parser.peek_token().token == Token::EOF).then_some(Statement::CreateProcedure {
        name: function.name,
        or_alter: false,
        params: None,
        language: function.language,
        body: CreateProcedureBody::BeginAtomic(body),
    })
}
