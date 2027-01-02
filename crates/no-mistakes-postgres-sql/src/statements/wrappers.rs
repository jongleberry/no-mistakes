use crate::source::{explain_execution, PostgresSqlExecution};
use sqlparser::ast::Statement;

pub fn walk_executed<'a>(statement: &'a Statement, out: &mut Vec<&'a Statement>) {
    match statement {
        Statement::Explain {
            analyze,
            query_plan,
            estimate,
            format,
            options,
            statement,
            ..
        } => {
            if explain_execution(
                *analyze,
                *query_plan,
                *estimate,
                *format,
                options.as_deref(),
            ) == PostgresSqlExecution::ExecutesForAnalysis
            {
                walk_executed(statement, out);
            }
        }
        Statement::Prepare { statement, .. } => walk_executed(statement, out),
        Statement::CreateFunction(_) | Statement::CreateProcedure { .. } => {}
        other => out.push(other),
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "wrappers_tests.rs"]
mod wrappers_tests;
