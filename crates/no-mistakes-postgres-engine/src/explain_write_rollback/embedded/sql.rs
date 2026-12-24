//! SQL classification helpers for embedded EXPLAIN ANALYZE calls.
use no_mistakes_postgres_sql::direct_write_kind;
use no_mistakes_postgres_sql::source::{self, PostgresSqlExecution};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BinaryOperator, CallExpression, Expression};
use sqlparser::{
    ast::{DescribeAlias, Statement},
    dialect::PostgreSqlDialect,
    keywords::Keyword,
    parser::Parser,
    tokenizer::{Token, Tokenizer},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum SqlStep {
    Begin,
    Commit,
    Rollback,
    Write(&'static str),
    Unanalyzable(&'static str),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmbeddedSqlExplainOutcome {
    Safe,
    Write { kind: &'static str },
    Unanalyzable(&'static str),
}

/// True when the first SQL token (ignoring whitespace and comments) is `EXPLAIN`.
pub fn starts_with_explain(sql: &str) -> bool {
    matches!(first_token(sql), Some(Token::Word(word)) if word.keyword == Keyword::EXPLAIN)
}

/// Whether the text from the start of a query shows what kind of statement it is.
/// An interpolated value at the start does not.
pub fn starts_with_statement(sql: &str) -> bool {
    match first_token(sql) {
        Some(Token::Word(word)) => word.keyword != Keyword::NoKeyword,
        token => token == Some(Token::LParen),
    }
}

/// The same for a fragment, which may also be a clause from inside a query.
pub fn fragment_starts_statement(sql: &str) -> bool {
    crate::embedded::dml_kind::top_level_dml_kind(sql).is_some()
}

fn first_token(sql: &str) -> Option<Token> {
    Tokenizer::new(&PostgreSqlDialect {}, sql)
        .tokenize()
        .ok()?
        .into_iter()
        .find(|token| !matches!(token, Token::Whitespace(_)))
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
        if starts_with_explain(sql) || sql.to_ascii_uppercase().contains("EXPLAIN") {
            return vec![SqlStep::Unanalyzable(
                "SQL query could not be parsed completely",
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
                    )),
                    PostgresSqlExecution::NonExecuting => {}
                }
            }
            Statement::ExplainTable { .. } => steps.push(SqlStep::Unanalyzable(
                "EXPLAIN SQL text could not be statically resolved",
            )),
            _ => {}
        }
    }
    steps
}

/// Analyze one recovered SQL string for executing `EXPLAIN ANALYZE` writes.
pub fn analyze_sql(sql: &str) -> EmbeddedSqlExplainOutcome {
    if !starts_with_explain(sql) && !sql.to_ascii_uppercase().contains("EXPLAIN") {
        return EmbeddedSqlExplainOutcome::Safe;
    }
    for step in sql_steps(sql) {
        match step {
            SqlStep::Write(kind) => return EmbeddedSqlExplainOutcome::Write { kind },
            SqlStep::Unanalyzable(reason) => {
                return EmbeddedSqlExplainOutcome::Unanalyzable(reason)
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
