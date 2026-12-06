use super::super::super::super::source::RelationRead;
use super::super::super::LocatedStatement;
use super::is_set_config;
use crate::erased_visit::VisitErased;
use crate::fx::FxHashSet;
use sqlparser::ast::Statement;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan, Word};

use super::super::word;

pub(super) fn omitted_queries_status(
    tokens: &[TokenWithSpan],
    produced: &[LocatedStatement],
    recovered_sites: &FxHashSet<(usize, usize)>,
) -> (bool, bool) {
    let complete_chunks: Vec<_> = produced
        .iter()
        .filter(|item| {
            !item.function_projection && item.recovery_failure.is_none() && item.complete
        })
        .filter_map(|item| chunk_bounds(item.chunk_tokens.as_deref()?))
        .collect();
    let (mut safe, mut has_set_config) = (true, false);
    for chunk in super::super::super::super::chunks::located_chunks(tokens) {
        if chunk_bounds(chunk).is_some_and(|bounds| complete_chunks.contains(&bounds)) {
            continue;
        }
        let code: Vec<_> = chunk
            .iter()
            .filter(|item| !matches!(item.token, Token::Whitespace(_)))
            .collect();
        let (chunk_safe, chunk_set_config) = scan_chunk(&code, recovered_sites);
        safe &= chunk_safe;
        has_set_config |= chunk_set_config;
    }
    (safe, has_set_config)
}

fn chunk_bounds(tokens: &[TokenWithSpan]) -> Option<((u64, u64), (u64, u64))> {
    let mut non_ws = tokens
        .iter()
        .filter(|item| !matches!(item.token, Token::Whitespace(_)));
    let first = non_ws.next()?.span.start;
    let last = non_ws.next_back().map_or(first, |item| item.span.end);
    Some(((first.line, first.column), (last.line, last.column)))
}

fn scan_chunk(
    code: &[&TokenWithSpan],
    recovered_sites: &FxHashSet<(usize, usize)>,
) -> (bool, bool) {
    let (mut safe, mut has_set_config) = (true, false);
    let mut at = 0;
    while at < code.len() {
        let prev = at.checked_sub(1).map(|idx| &code[idx].token);
        let next = code.get(at + 1).map(|item| &item.token);
        let token = &code[at].token;
        if is_field_or_assign(prev, next) {
            at += 1;
            continue;
        }
        if is_opaque_sql_keyword(token, next) {
            safe = false;
            at += 1;
            continue;
        }
        let is_perform = word(token, "PERFORM");
        let is_query = [
            "SELECT", "WITH", "VALUES", "INSERT", "UPDATE", "DELETE", "MERGE",
        ]
        .iter()
        .any(|name| word(token, name));
        if !is_perform && !is_query {
            at += 1;
            continue;
        }
        let end = at + query_end(&code[at..]);
        let parsed = if is_perform {
            parsed_perform(&code[at + 1..end])
        } else {
            parsed_located_statement(&code[at..end])
        };
        let (query_safe, query_set_config) = parsed.map_or((false, false), |statement| {
            omitted_query_safety(statement, recovered_sites)
        });
        safe &= query_safe;
        has_set_config |= query_set_config;
        at = end;
    }
    (safe, has_set_config)
}

fn is_field_or_assign(prev: Option<&Token>, next: Option<&Token>) -> bool {
    matches!(prev, Some(Token::Period))
        || matches!(
            next,
            Some(Token::Assignment | Token::Eq | Token::Period | Token::LBracket)
        )
}

fn is_opaque_sql_keyword(token: &Token, next: Option<&Token>) -> bool {
    [
        "TABLE", "LOCK", "EXECUTE", "CALL", "COPY", "TRUNCATE", "CREATE", "ALTER", "DROP",
        "VACUUM", "ANALYZE", "CLUSTER", "REINDEX", "REFRESH", "DO",
    ]
    .iter()
    .any(|name| word(token, name))
        || (word(token, "RETURN") && next.is_some_and(|next| word(next, "QUERY")))
}

fn parsed_perform(code: &[&TokenWithSpan]) -> Option<Statement> {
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

fn parsed_located_statement(code: &[&TokenWithSpan]) -> Option<Statement> {
    if code
        .iter()
        .any(|item| super::super::ranges::marker(&item.token))
    {
        return None;
    }
    let mut tokens: Vec<_> = code.iter().map(|item| (*item).clone()).collect();
    super::super::super::query_locks::rewrite_located(&mut tokens);
    super::super::super::between::normalize_symmetric(&mut tokens).then_some(())?;
    super::super::super::select_into::normalize(&mut tokens).then_some(())?;
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(tokens);
    let statement = parser.parse_statement().ok()?;
    (parser.peek_token().token == Token::EOF).then_some(statement)
}

fn omitted_query_safety(
    statement: Statement,
    recovered_sites: &FxHashSet<(usize, usize)>,
) -> (bool, bool) {
    let relation_safe = statement.visit_erased(&mut RelationRead).is_continue();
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
