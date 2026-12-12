use super::{assignment, word};
use sqlparser::ast::{SetExpr, Statement};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::Token;
mod cursor;
pub(super) use cursor::{
    bound_cursor_args, cursor_arg_value, cursor_count, fetch_into, open_query_start,
};
use cursor::{cursor_move, cursor_reference_len, fetch, open, static_execute};
mod loops;
pub(super) use loops::{
    for_header_projection, foreach_array_start, foreach_header, foreach_targets,
};

pub(super) fn matches(code: &[&Token]) -> bool {
    // BodyState dispatches only nonempty chunks here.
    let first = code[0];
    if word(first, "GET") {
        return diagnostics(code);
    }
    if word(first, "OPEN") {
        return open(&code[1..]);
    }
    if word(first, "FETCH") {
        return fetch(&code[1..]);
    }
    if word(first, "MOVE") {
        return cursor_move(&code[1..]);
    }
    word(first, "CLOSE") && cursor_reference_len(code[1..].iter().copied()) == Some(code.len() - 1)
}

pub(super) fn cursor_reference(code: &[&Token]) -> bool {
    cursor_reference_len(code.iter().copied()) == Some(code.len())
}

pub(super) fn dml(code: &[&Token]) -> bool {
    matches!(
        parsed_statement(code, false),
        Some(
            Statement::Insert(_)
                | Statement::Update(_)
                | Statement::Delete(_)
                | Statement::Merge(_)
        )
    )
}

pub(super) fn query(code: &[&Token]) -> bool {
    matches!(parsed_statement(code, false), Some(Statement::Query(_)))
}

pub(super) fn perform_query(code: &[&Token]) -> bool {
    matches!(parsed_statement(code, true), Some(Statement::Query(_)))
}

fn row_query_projection(code: &[&Token]) -> Option<bool> {
    let statement = parsed_statement(code, false)?;
    let valid = match &statement {
        Statement::Query(query) => match query.body.as_ref() {
            SetExpr::Insert(statement)
            | SetExpr::Update(statement)
            | SetExpr::Delete(statement) => dml_returning(statement),
            _ => true,
        },
        statement => dml_returning(statement),
    };
    valid.then(|| super::super::super::source::has_relation(&statement))
}

fn dml_returning(statement: &Statement) -> bool {
    let returning = match statement {
        Statement::Insert(statement) => &statement.returning,
        Statement::Update(statement) => &statement.returning,
        Statement::Delete(statement) => &statement.returning,
        _ => return false,
    };
    returning.as_ref().is_some_and(|items| !items.is_empty())
}

pub(super) fn parsed_statement(code: &[&Token], allow_symmetric: bool) -> Option<Statement> {
    if code.is_empty() || code.iter().any(|token| super::ranges::marker(token)) {
        return None;
    }
    let tokens = super::super::query_locks::compatible_tokens(code);
    let mut tokens = tokens
        .into_iter()
        .map(sqlparser::tokenizer::TokenWithSpan::wrap)
        .collect();
    let normalized_between = if allow_symmetric {
        super::super::between::normalize_symmetric(&mut tokens)
    } else {
        super::super::between::normalize_asymmetric(&mut tokens)
    };
    if !normalized_between || !super::super::select_into::normalize(&mut tokens) {
        return None;
    }
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(tokens);
    let statement = parser.parse_statement().ok()?;
    (parser.peek_token().token == Token::EOF).then_some(statement)
}

fn diagnostics(code: &[&Token]) -> bool {
    diagnostic_targets(code).is_some()
}

pub(super) fn diagnostic_targets(code: &[&Token]) -> Option<Vec<std::ops::Range<usize>>> {
    let stacked = code.get(1).is_some_and(|token| word(token, "STACKED"));
    let qualified = stacked || code.get(1).is_some_and(|token| word(token, "CURRENT"));
    let at = 1 + usize::from(qualified);
    if !code.get(at).is_some_and(|token| word(token, "DIAGNOSTICS")) {
        return None;
    }
    let mut offset = at + 1;
    assignment::comma_parts(&code[offset..])?
        .into_iter()
        .map(|part| {
            let end = assignment::target_end(part)?;
            let range = offset..offset + end;
            offset += part.len() + 1;
            (part.len() == end + 2 && diagnostic_item(part[end + 1], stacked)).then_some(range)
        })
        .collect()
}

fn diagnostic_item(token: &Token, stacked: bool) -> bool {
    const CURRENT: &[&str] = &["ROW_COUNT", "PG_ROUTINE_OID", "PG_CONTEXT"];
    const STACKED: &[&str] = &[
        "RETURNED_SQLSTATE",
        "COLUMN_NAME",
        "CONSTRAINT_NAME",
        "PG_DATATYPE_NAME",
        "MESSAGE_TEXT",
        "TABLE_NAME",
        "SCHEMA_NAME",
        "PG_EXCEPTION_DETAIL",
        "PG_EXCEPTION_HINT",
        "PG_EXCEPTION_CONTEXT",
        "PG_CONTEXT",
    ];
    let names = if stacked { STACKED } else { CURRENT };
    names.iter().any(|name| word(token, name))
}
