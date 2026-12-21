use super::{
    location_offset, push_schema_statement, CallRange, DynamicSql, ExecutionState, RoutineBody,
    Token, TokenWithSpan,
};
use sqlparser::ast::Statement;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;

pub(super) fn push_query_payload(
    body: &RoutineBody,
    chunk: &[TokenWithSpan],
    chunk_end: usize,
    ordinal: usize,
    executed: bool,
    result: &mut Vec<DynamicSql>,
) {
    let code: Vec<_> = chunk
        .iter()
        .filter(|token| !matches!(token.token, Token::Whitespace(_)))
        .collect();
    // A complete SQL DECLARE CURSOR already owns its query's calls. A PL/pgSQL
    // declaration with cursor parameters is not necessarily a SQL DECLARE AST.
    if complete_sql_declare(&code) {
        return;
    }
    let mut remaining = code.as_slice();
    while let Some(at) = query_start(remaining) {
        let query = remaining[at + 1];
        let loop_at = if keyword(remaining[at], "IN") {
            crate::parse::procedural_boundary::find(
                remaining
                    .iter()
                    .map(|token| &token.token)
                    .enumerate()
                    .skip(at + 2),
                "LOOP",
            )
        } else {
            None
        };
        let end = loop_at.map_or(chunk_end, |at| token_offset(body, remaining[at]));
        // A declared cursor's query is parsed now but runs only when opened later.
        let executed = executed && !remaining[..at].iter().any(|token| keyword(token, "CURSOR"));
        push_payload(body, query, end, ordinal, executed, result);
        let Some(loop_at) = loop_at else {
            break;
        };
        remaining = &remaining[loop_at + 1..];
    }
}

fn query_start(tokens: &[&TokenWithSpan]) -> Option<usize> {
    let mut open = false;
    tokens.windows(2).enumerate().find_map(|(at, pair)| {
        open |= keyword(pair[0], "OPEN");
        let for_query = keyword(pair[0], "FOR");
        let in_query = keyword(pair[0], "IN");
        let checks_is = keyword(pair[0], "IS");
        let starts_query = (for_query || in_query || checks_is)
            && (keyword(pair[1], "SELECT")
                || keyword(pair[1], "WITH")
                || keyword(pair[1], "VALUES") && !checks_is
                || in_query
                    && ["INSERT", "UPDATE", "DELETE"]
                        .iter()
                        .any(|kind| keyword(pair[1], kind))
                || for_query && open && parenthesized_query(&tokens[at + 1..]));
        starts_query.then_some(at)
    })
}

fn parenthesized_query(tokens: &[&TokenWithSpan]) -> bool {
    matches!(tokens[0].token, Token::LParen)
        && tokens
            .iter()
            .find(|token| !matches!(token.token, Token::LParen))
            .is_some_and(|token| {
                ["SELECT", "WITH", "VALUES"]
                    .iter()
                    .any(|expected| keyword(token, expected))
            })
}

fn token_offset(body: &RoutineBody, token: &TokenWithSpan) -> usize {
    location_offset(&body.sql, token.span.start.line, token.span.start.column)
        .expect("token belongs to the routine body")
}

fn push_payload(
    body: &RoutineBody,
    query: &TokenWithSpan,
    end: usize,
    ordinal: usize,
    executed: bool,
    result: &mut Vec<DynamicSql>,
) {
    let start = token_offset(body, query);
    assert!(start < end, "validated query starts before its chunk end");
    let execution = if executed {
        ExecutionState::Definite
    } else {
        ExecutionState::Conditional
    };
    push_schema_statement(
        body,
        start..end,
        ordinal,
        execution,
        (false, false, false),
        &[],
        result,
    );
    let payload = result.last_mut().expect("query payload was just added");
    payload.query_payload = true;
    // Slicing at the query must not move first-line calls to column one. Keep the
    // source column without reintroducing the procedural FOR/cursor prefix.
    let column = body
        .peeled_column_offset
        .map_or(query.span.start.column as usize, |offset| {
            physical_position(body, offset, start).1
        });
    let padding = column.saturating_sub(1);
    payload.sql.insert_str(0, &" ".repeat(padding));
    let first = payload.source_bytes[0];
    payload
        .source_bytes
        .splice(..0, std::iter::repeat_n(first, padding));
    payload.call_range = Some(CallRange {
        start,
        end,
        physical: body.peeled_column_offset.map(|column| {
            (
                physical_position(body, column, start),
                physical_position(body, column, end),
            )
        }),
    });
}

fn physical_position(body: &RoutineBody, first_column_offset: usize, at: usize) -> (usize, usize) {
    let prefix = &body.sql[..at];
    let line = body.line + prefix.bytes().filter(|byte| *byte == b'\n').count();
    let line_start = prefix.rfind('\n').map_or(0, |at| at + 1);
    let column = prefix[line_start..].chars().count() + 1;
    (
        line,
        column
            + if line_start == 0 {
                first_column_offset
            } else {
                0
            },
    )
}

fn complete_sql_declare(code: &[&TokenWithSpan]) -> bool {
    if !code.first().is_some_and(|token| keyword(token, "DECLARE")) {
        return false;
    }
    let tokens = code.iter().map(|token| (*token).clone()).collect();
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(tokens);
    matches!(parser.parse_statement(), Ok(Statement::Declare { .. }))
        && parser.peek_token().token == Token::EOF
}

fn keyword(token: &TokenWithSpan, expected: &str) -> bool {
    matches!(&token.token, Token::Word(word)
        if word.quote_style.is_none() && word.value.eq_ignore_ascii_case(expected))
}
