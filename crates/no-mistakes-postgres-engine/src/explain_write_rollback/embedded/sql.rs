//! SQL classification helpers for embedded EXPLAIN ANALYZE calls.
use crate::explain_write_rollback::{self, WritePlan};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BinaryOperator, CallExpression, Expression};
use sqlparser::{
    ast::Statement,
    dialect::PostgreSqlDialect,
    keywords::Keyword,
    parser::Parser,
    tokenizer::{Location, Token, Tokenizer},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SqlTxAction {
    Begin,
    Commit,
    Rollback,
    None,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmbeddedSqlExplainOutcome {
    Safe,
    Write {
        kind: &'static str,
        committed_in_sql: bool,
    },
    Unanalyzable(&'static str),
}

/// True when the first SQL token (ignoring whitespace and comments) is `EXPLAIN`.
pub fn starts_with_explain(sql: &str) -> bool {
    let dialect = PostgreSqlDialect {};
    Tokenizer::new(&dialect, sql)
        .tokenize()
        .ok()
        .and_then(|tokens| {
            tokens
                .into_iter()
                .find(|token| !matches!(token, Token::Whitespace(_)))
        })
        .is_some_and(|token| matches!(token, Token::Word(word) if word.keyword == Keyword::EXPLAIN))
}

/// Classify the net transaction-boundary effect of a single SQL string.
pub fn tx_action(sql: &str) -> SqlTxAction {
    let Some((statements, _)) = parse_sql_statements(sql) else {
        return SqlTxAction::None;
    };
    let mut action = SqlTxAction::None;
    for stmt in &statements {
        match stmt {
            Statement::StartTransaction { .. } => action = SqlTxAction::Begin,
            Statement::Commit { .. } => action = SqlTxAction::Commit,
            Statement::Rollback {
                savepoint: None, ..
            } => action = SqlTxAction::Rollback,
            _ => {}
        }
    }
    action
}

/// Analyze one recovered SQL string for executing `EXPLAIN ANALYZE` writes.
pub fn analyze_sql(sql: &str) -> EmbeddedSqlExplainOutcome {
    if !starts_with_explain(sql) && !sql.to_ascii_uppercase().contains("EXPLAIN") {
        return EmbeddedSqlExplainOutcome::Safe;
    }
    let Some((statements, locations)) = parse_sql_statements(sql) else {
        return EmbeddedSqlExplainOutcome::Unanalyzable("SQL query could not be parsed completely");
    };
    let file = explain_write_rollback::collect(&statements, &locations);
    if let Some(WritePlan {
        kind, autocommit, ..
    }) = file.writes.first()
    {
        return EmbeddedSqlExplainOutcome::Write {
            kind,
            committed_in_sql: !autocommit,
        };
    }
    if let Some(item) = file.unanalyzable.first() {
        return EmbeddedSqlExplainOutcome::Unanalyzable(item.reason);
    }
    if statements
        .iter()
        .any(|stmt| matches!(stmt, Statement::ExplainTable { .. }))
    {
        return EmbeddedSqlExplainOutcome::Unanalyzable(
            "EXPLAIN SQL text could not be statically resolved",
        );
    }
    EmbeddedSqlExplainOutcome::Safe
}

fn parse_sql_statements(sql: &str) -> Option<(Vec<Statement>, Vec<Location>)> {
    let dialect = PostgreSqlDialect {};
    let tokens = Tokenizer::new(&dialect, sql)
        .tokenize_with_location()
        .ok()?;
    let locations: Vec<Location> = statement_locations(&tokens);
    let mut parser = Parser::new(&dialect).with_tokens_with_locations(tokens);
    let statements = parser.parse_statements().ok()?;
    Some((statements, locations))
}

fn statement_locations(tokens: &[sqlparser::tokenizer::TokenWithSpan]) -> Vec<Location> {
    let mut out = Vec::new();
    let mut expect_start = true;
    for tok in tokens {
        match &tok.token {
            Token::Whitespace(_) | Token::EOF => {}
            Token::SemiColon => expect_start = true,
            _ if expect_start => {
                out.push(tok.span.start);
                expect_start = false;
            }
            _ => {}
        }
    }
    out
}

/// Extract a leading static string prefix for dynamic calls (e.g. `"EXPLAIN " + x`)
/// so unanalyzable EXPLAIN calls are not missed.
pub(super) fn dynamic_prefix(call: &CallExpression<'_>) -> Option<String> {
    let first = crate::embedded::first_call_argument(call)?;
    leading_string_prefix(first)
}

fn leading_string_prefix(expr: &Expression<'_>) -> Option<String> {
    match unwrap_ts_wrappers(expr) {
        Expression::StringLiteral(lit) => {
            Some(no_mistakes_ts_facts::ast::js_literal(lit).into_owned())
        }
        Expression::BinaryExpression(bin) if bin.operator == BinaryOperator::Addition => {
            leading_string_prefix(&bin.left)
        }
        _ => None,
    }
}
