//! SQL classification helpers for embedded EXPLAIN ANALYZE calls.
use no_mistakes_postgres_sql::direct_write_kind;
use no_mistakes_postgres_sql::source::{self, PostgresSqlExecution};
use no_mistakes_postgres_sql::statement_start::{explain_may_execute, is_marker};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BinaryOperator, CallExpression, Expression};
use sqlparser::{
    ast::{DescribeAlias, Statement},
    dialect::PostgreSqlDialect,
    parser::Parser,
    tokenizer::{Token, Tokenizer},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum SqlStep {
    Begin,
    Commit,
    Rollback,
    Write(&'static str),
    Unanalyzable(&'static str, Option<crate::SqlResidualReason>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmbeddedSqlExplainOutcome {
    Safe,
    Write {
        kind: &'static str,
    },
    Unanalyzable {
        message: &'static str,
        reason: Option<crate::SqlResidualReason>,
    },
}

/// Whether a query whose text starts with `known`, and then cannot be read, may
/// be an `EXPLAIN`. Nothing known, or a value in the first position, may be one.
/// A known start that is another statement is not. `open` says that more text
/// may follow what is known.
pub fn unread_may_explain(known: &str, open: bool) -> bool {
    if explain_may_execute(known) {
        return true;
    }
    let mut tokens = Vec::new();
    // An error later in the text keeps the tokens read before it.
    let _ =
        Tokenizer::new(&PostgreSqlDialect {}, known).tokenize_with_location_into_buf(&mut tokens);
    let tokens: Vec<&Token> = tokens
        .iter()
        .map(|token| &token.token)
        .filter(|token| !matches!(token, Token::Whitespace(_)))
        .collect();
    if tokens.is_empty() {
        return true;
    }
    // Each statement's start is its own. An empty last segment is a statement
    // that was not read at all only when the text may continue there.
    let mut segments = tokens.split(|token| **token == Token::SemiColon).peekable();
    let mut may = false;
    while let Some(segment) = segments.next() {
        if segment.is_empty() {
            may |= open && segments.peek().is_none();
            continue;
        }
        may |= segment.first().is_some_and(|token| match token {
            Token::Placeholder(_) | Token::Char('\0') => true,
            // The markers that stand for a value which was not read.
            Token::Word(word) => is_marker(&word.value),
            _ => false,
        });
    }
    may
}

/// Every statement of `sql`, or `None` when any of it cannot be parsed.
pub(super) fn parse(sql: &str) -> Option<Vec<Statement>> {
    let dialect = PostgreSqlDialect {};
    let tokens = Tokenizer::new(&dialect, sql)
        .tokenize_with_location()
        .ok()?;
    Parser::new(&dialect)
        .with_tokens_with_locations(tokens)
        .parse_statements()
        .ok()
}

/// Parse one SQL string into ordered transaction-boundary and EXPLAIN-write steps.
pub(super) fn sql_steps(sql: &str) -> Vec<SqlStep> {
    let Some(statements) = parse(sql) else {
        if explain_may_execute(sql) {
            return vec![SqlStep::Unanalyzable(
                "SQL query could not be parsed completely",
                Some(crate::SqlResidualReason::InvalidSql),
            )];
        }
        return Vec::new();
    };
    let mut steps = Vec::new();
    for stmt in &statements {
        match stmt {
            Statement::StartTransaction { .. } => steps.push(SqlStep::Begin),
            Statement::Commit { chain, .. } => {
                steps.push(SqlStep::Commit);
                if *chain {
                    steps.push(SqlStep::Begin);
                }
            }
            Statement::Rollback {
                savepoint: None,
                chain,
            } => {
                steps.push(SqlStep::Rollback);
                if *chain {
                    steps.push(SqlStep::Begin);
                }
            }
            Statement::Explain {
                describe_alias: DescribeAlias::Explain,
                analyze,
                query_plan,
                estimate,
                format,
                options,
                statement,
                ..
            } => {
                let Some(kind) = direct_write_kind(statement) else {
                    continue;
                };
                match source::explain_execution(
                    *analyze,
                    *query_plan,
                    *estimate,
                    *format,
                    options.as_deref(),
                ) {
                    PostgresSqlExecution::ExecutesForAnalysis => steps.push(SqlStep::Write(kind)),
                    PostgresSqlExecution::Unknown => steps.push(SqlStep::Unanalyzable(
                        "EXPLAIN options could not be statically evaluated",
                        None,
                    )),
                    PostgresSqlExecution::NonExecuting => {}
                }
            }
            Statement::ExplainTable { .. } => steps.push(SqlStep::Unanalyzable(
                "EXPLAIN SQL text could not be statically resolved",
                Some(crate::SqlResidualReason::OpaqueSqlTail),
            )),
            _ => {}
        }
    }
    steps
}

/// Analyze one recovered SQL string for executing `EXPLAIN ANALYZE` writes.
pub fn analyze_sql(sql: &str) -> EmbeddedSqlExplainOutcome {
    if !explain_may_execute(sql) {
        return EmbeddedSqlExplainOutcome::Safe;
    }
    for step in sql_steps(sql) {
        match step {
            SqlStep::Write(kind) => return EmbeddedSqlExplainOutcome::Write { kind },
            SqlStep::Unanalyzable(message, reason) => {
                return EmbeddedSqlExplainOutcome::Unanalyzable { message, reason }
            }
            SqlStep::Begin | SqlStep::Commit | SqlStep::Rollback => {}
        }
    }
    EmbeddedSqlExplainOutcome::Safe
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
