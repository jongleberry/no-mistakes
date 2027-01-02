//! Single-pass per-statement query projection and read classification.
use crate::{
    parse::{partition_function_sources, LocatedStatement, PreparedSql, UtilityRecovery},
    source::{explain_execution, PostgresSqlExecution, PostgresSqlQuery, ResolvedQueries},
};
use sqlparser::{
    ast::{CopySource, Statement},
    tokenizer::{Location, TokenWithSpan},
};

#[path = "resolved_non_reading.rs"]
mod non_reading;
use non_reading::is_non_reading_statement;

#[derive(Debug, Default)]
pub struct ResolvedQueryBatch {
    pub parse_failed: bool,
    pub statements: Vec<ResolvedStatement>,
    pub resolved_queries: Vec<PostgresSqlQuery>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedStatement {
    Projected { start: usize, end: usize },
    NoRead,
    UnprojectedReadable,
}

pub fn extract_resolved_query_batch(sql: &str) -> ResolvedQueryBatch {
    let prepared = PreparedSql::new(sql);
    let mut locations = Vec::new();
    let mut resolved = ResolvedQueries::new(sql, true);
    let mut batch = ResolvedQueryBatch::default();
    match prepared.parse_policy_with_locations(Some(&mut locations)) {
        Ok(parsed) => {
            for (index, statement) in parsed.iter().enumerate() {
                batch.statements.push(classify_statement(
                    statement,
                    prepared.tokens(),
                    locations.get(index),
                    true,
                    &mut resolved,
                ));
            }
        }
        Err(_) => {
            let recovered = prepared.recover_statements(sql, false);
            let has_parse_failures = crate::migration::recovery_failures(&recovered)
                .iter()
                .any(|failure| failure.statement_unanalyzable);
            batch.parse_failed =
                !LocatedStatement::is_complete_utility_recovery(&recovered) || has_parse_failures;
            // Inspect recovery markers before partition_function_sources strips them.
            for item in &recovered {
                match item.utility_recovery {
                    Some(UtilityRecovery::Standalone) => {
                        batch.statements.push(ResolvedStatement::NoRead);
                    }
                    Some(UtilityRecovery::DoBody) => {
                        batch
                            .statements
                            .push(ResolvedStatement::UnprojectedReadable);
                    }
                    None => {}
                }
            }
            let (located, _) = partition_function_sources(recovered);
            for item in located {
                let tokens = item
                    .source
                    .as_deref()
                    .or(item.chunk_tokens.as_deref())
                    .unwrap_or_else(|| prepared.tokens());
                let start = item.policy_start();
                batch.statements.push(classify_statement(
                    &item.statement,
                    tokens,
                    Some(&start),
                    item.complete,
                    &mut resolved,
                ));
            }
        }
    }
    batch.resolved_queries = resolved.facts;
    batch
}

fn classify_statement(
    statement: &Statement,
    tokens: &[TokenWithSpan],
    start: Option<&Location>,
    complete: bool,
    resolved: &mut ResolvedQueries<'_>,
) -> ResolvedStatement {
    match statement {
        Statement::Explain {
            analyze,
            query_plan,
            estimate,
            format,
            options,
            statement: inner,
            ..
        } => match explain_execution(
            *analyze,
            *query_plan,
            *estimate,
            *format,
            options.as_deref(),
        ) {
            PostgresSqlExecution::NonExecuting => {
                if matches!(inner.as_ref(), Statement::Execute { parameters, .. } if !parameters.is_empty())
                {
                    ResolvedStatement::UnprojectedReadable
                } else {
                    ResolvedStatement::NoRead
                }
            }
            PostgresSqlExecution::ExecutesForAnalysis => {
                classify_statement(inner, tokens, start, complete, resolved)
            }
            PostgresSqlExecution::Unknown => ResolvedStatement::UnprojectedReadable,
        },
        Statement::Prepare {
            statement: inner, ..
        } => classify_statement(inner, tokens, start, complete, resolved),
        Statement::Query(_)
        | Statement::Insert(_)
        | Statement::Update(_)
        | Statement::Delete(_)
        | Statement::Merge(_)
        | Statement::CreateView(_)
        | Statement::Copy {
            source: CopySource::Query(_),
            to: true,
            ..
        }
        | Statement::Declare { .. } => {
            let start_idx = resolved.facts.len();
            resolved.collect(statement, tokens, start, complete);
            ResolvedStatement::Projected {
                start: start_idx,
                end: resolved.facts.len(),
            }
        }
        Statement::CreateTable(create) if create.query.is_some() => {
            let start_idx = resolved.facts.len();
            resolved.collect(statement, tokens, start, complete);
            ResolvedStatement::Projected {
                start: start_idx,
                end: resolved.facts.len(),
            }
        }
        other if is_non_reading_statement(other) => ResolvedStatement::NoRead,
        _ => ResolvedStatement::UnprojectedReadable,
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "resolved_explain_analyse_tests.rs"]
mod resolved_explain_analyse_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "resolved_tests.rs"]
mod resolved_tests;
