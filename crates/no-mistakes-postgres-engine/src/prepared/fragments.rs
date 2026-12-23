use crate::fx::FxHashMap;
use crate::{EmbeddedSqlFileFacts, SqlStatementFileFacts};
use std::collections::HashMap;
use std::sync::Arc;
mod inputs;
mod locations;
mod parse;
use parse::statement_facts;
pub struct PreparedSqlFragment {
    pub line: u32,
    pub original_line: u32,
    pub append_site: Option<u32>,
    pub sql: Arc<str>,
    pub statements: Arc<SqlStatementFileFacts>,
    pub enumerated: bool,
    returned: bool,
    executor_lines: Vec<u32>,
    pub synthetic_context: bool,
    origin: Option<locations::FragmentOrigin>,
    pub physical_sites: FxHashMap<crate::statements::SqlFactSite, usize>,
}

impl PreparedSqlFragment {
    /// A returned value whose final text cannot start a statement is not SQL.
    pub fn is_returned_non_statement(&self) -> bool {
        self.returned && !no_mistakes_postgres_sql::statement_start::can_start_statement(&self.sql)
    }

    pub fn is_call_fallback(&self) -> bool {
        !self.executor_lines.is_empty()
    }

    pub fn suppressed_executor_line(&self, source: Option<&str>, rule: &str) -> Option<usize> {
        let source = source?;
        let first = *self.executor_lines.first()?;
        self.executor_lines
            .iter()
            .all(|line| {
                no_mistakes_rule_kernel::disable_comments::matching_disable_directive(
                    source,
                    Some(*line),
                    rule,
                )
                .is_some()
            })
            .then_some(first as usize)
    }
}

/// Parse each unexecuted recovered builder text once within its projection.
pub fn collect(file: &EmbeddedSqlFileFacts) -> Vec<PreparedSqlFragment> {
    let mut parsed = HashMap::new();
    inputs::collect(file)
        .into_iter()
        .map(|fragment| {
            let call_fallback = !fragment.executor_lines.is_empty();
            let located = fragment.span.is_some() || call_fallback || !fragment.origins.is_empty();
            let key = (
                fragment.sql.to_string(),
                fragment.binds.to_vec(),
                located,
                call_fallback,
            );
            let (statements, sql) = parsed.entry(key).or_insert_with(|| {
                let (facts, sql) =
                    statement_facts(fragment.sql, fragment.binds, located, call_fallback);
                (Arc::new(facts), sql)
            });
            PreparedSqlFragment {
                line: fragment.line,
                original_line: fragment.original_line,
                append_site: fragment.append_site,
                sql: fragment.sql.into(),
                statements: Arc::clone(statements),
                enumerated: fragment.enumerated,
                returned: fragment.returned,
                executor_lines: fragment.executor_lines,
                synthetic_context: sql.len() != fragment.sql.len(),
                origin: fragment.span.map(|span| locations::FragmentOrigin {
                    span,
                    sql: fragment.sql.into(),
                    prefix_size: sql.len() - fragment.sql.len(),
                }),
                physical_sites: locations::collect(
                    statements,
                    sql,
                    fragment.sql,
                    fragment.origins,
                    fragment.origin_start,
                ),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
