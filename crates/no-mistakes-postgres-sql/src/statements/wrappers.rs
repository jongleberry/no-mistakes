use crate::source::{explain_execution, PostgresSqlExecution};
use crate::types::SqlUnanalyzableStatement;
use sqlparser::ast::{Spanned, Statement};
use sqlparser::tokenizer::Location;
use std::ops::ControlFlow;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutedWalk {
    Executed,
    NotExecuted,
    Unknown,
}

#[must_use]
pub fn walk_executed<'a>(statement: &'a Statement, out: &mut Vec<&'a Statement>) -> ExecutedWalk {
    match statement {
        Statement::Explain {
            analyze,
            query_plan,
            estimate,
            format,
            options,
            statement,
            ..
        } => match explain_execution(
            *analyze,
            *query_plan,
            *estimate,
            *format,
            options.as_deref(),
        ) {
            PostgresSqlExecution::ExecutesForAnalysis => walk_executed(statement, out),
            PostgresSqlExecution::NonExecuting => ExecutedWalk::NotExecuted,
            PostgresSqlExecution::Unknown => ExecutedWalk::Unknown,
        },
        Statement::Prepare { statement, .. } => walk_executed(statement, out),
        Statement::CreateFunction(_) | Statement::CreateProcedure { .. } => {
            ExecutedWalk::NotExecuted
        }
        other => {
            out.push(other);
            ExecutedWalk::Executed
        }
    }
}

pub(crate) fn unknown_explain_failure(
    statement: &Statement,
    start: Option<Location>,
    procedural_body: bool,
) -> SqlUnanalyzableStatement {
    let at = start
        .filter(|loc| loc.line > 0)
        .unwrap_or_else(|| statement.span().start);
    let mut insert_keyword_count = 0;
    // An undecidable plan can still be known not to supply any column values.
    let mut may_write = false;
    let _: ControlFlow<()> = crate::erased_visit_fn::visit_statements(statement, |stmt| {
        may_write |= matches!(
            stmt,
            Statement::Insert(_)
                | Statement::Update(_)
                | Statement::Merge(_)
                | Statement::Execute { .. }
        );
        insert_keyword_count += usize::from(matches!(stmt, Statement::Insert(_)));
        ControlFlow::Continue(())
    });
    SqlUnanalyzableStatement {
        line: at.line.max(1) as usize,
        error_line: None,
        column: at.column.max(1) as usize,
        head: "EXPLAIN".to_owned(),
        ratchet_text: String::new(),
        valid_unsupported: false,
        unsupported_index: None,
        procedural_body,
        beside_unread: false,
        source_order: Vec::new(),
        insert_keyword_count,
        recovered_insert_count: 0,
        has_top_level_not_exists: false,
        schema_unanalyzable: false,
        rolled_back_for_replay: false,
        statement_unanalyzable: true,
        cascade_drop: false,
        drop_routine: false,
        restricted_routine_schemas: None,
        preserves_table_presence: false,
        unknown_explain_may_write: Some(may_write),
        column_scope: Default::default(),
    }
}

pub(crate) fn merge_parse_failures(
    existing: &[SqlUnanalyzableStatement],
    unknown: Vec<SqlUnanalyzableStatement>,
) -> Vec<SqlUnanalyzableStatement> {
    if unknown.is_empty() {
        return existing.to_vec();
    }
    let mut merged = existing.to_vec();
    merged.extend(unknown);
    merged.sort_by_key(|failure| (failure.line, failure.column));
    merged
}

pub(crate) fn collect_executed<'a>(
    statement: &'a Statement,
    start: Option<Location>,
    out: &mut Vec<&'a Statement>,
    unknown: &mut Vec<SqlUnanalyzableStatement>,
) {
    if walk_executed(statement, out) == ExecutedWalk::Unknown {
        unknown.push(unknown_explain_failure(statement, start, false));
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "wrappers_tests.rs"]
mod wrappers_tests;
