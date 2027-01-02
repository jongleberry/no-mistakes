//! Native SQL projections from one prepared parse per selected source.
use super::Entry;
use crate::{
    explain_write_rollback::{self, ExplainWriteRollbackFile},
    SqlSchemaFileFacts, SqlStatementFileFacts,
};
use no_mistakes_postgres_sql::parse::PreparedSql;
use no_mistakes_postgres_sql::statement_start::script_explain_may_execute;
mod parse;
mod schema;
use parse::{Parsed, Recovery};
use sqlparser::{keywords::Keyword, tokenizer::TokenWithSpan};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
pub mod statement_sources;

pub struct SqlDemand {
    pub postgres_body_bounds: bool,
    pub postgres_bounds: bool,
    pub postgres_catalog_usage: bool,
    pub postgres_duplicate_keyed_lookups: bool,
    pub postgres_grouping: bool,
    pub postgres_resolved_queries: bool,
    pub postgres_index_probes: bool,
    pub postgres_json_writes: bool,
    pub postgres_lock_inventory: bool,
    pub postgres_query_complexity: bool,
    pub postgres_sql_failure_lines: bool,
    pub postgres_view_uses: bool,
}

pub type Row<T> = (
    PathBuf,
    Option<Entry<SqlSchemaFileFacts>>,
    Option<Entry<Vec<SqlStatementFileFacts>>>,
    Option<Entry<ExplainWriteRollbackFile>>,
    Option<T>,
);

pub fn project<T>(
    path: &Path,
    source: Entry<str>,
    plan: &SqlDemand,
    schema_selected: bool,
    dml_selected: bool,
    explain_selected: bool,
    ratchet: impl FnOnce(Option<(&str, &[TokenWithSpan], bool)>) -> Option<T>,
) -> Row<T> {
    let prepared = source
        .as_ref()
        .map(|source| (source, PreparedSql::new(source)));
    let explain_absent = explain_selected
        && prepared
            .as_ref()
            .is_ok_and(|(_, sql)| !script_explain_may_execute(sql.normalized()));
    if explain_absent && !schema_selected && !dml_selected {
        return (
            path.to_path_buf(),
            None,
            None,
            Some(Ok(Arc::default())),
            None,
        );
    }
    let mut recovery = Recovery::default();
    let parsed = prepared.map(|(source, prepared)| {
        recovery.parse(
            source,
            prepared,
            plan,
            schema_selected,
            dml_selected,
            explain_selected,
        )
    });
    let Recovery {
        statement_locations,
        no_complete_statements,
        complete_utility_recovery,
        complete_standalone_utility_recovery,
    } = recovery;
    let ratchet_file = ratchet(parsed.as_ref().ok().map(
        |Parsed {
             failures, prepared, ..
         }| {
            (
                source.as_ref().unwrap().as_ref(),
                prepared.tokens(),
                !failures.is_empty(),
            )
        },
    ));
    let write_plans = (explain_selected && !explain_absent)
        .then(|| {
            parsed
                .as_ref()
                .map(
                    |Parsed {
                         statements, failed, ..
                     }| {
                        let plans = if *failed && !complete_standalone_utility_recovery {
                            explain_write_rollback::unparseable()
                        } else if statement_locations.len() != statements.len() {
                            explain_write_rollback::partial_program()
                        } else {
                            explain_write_rollback::collect(statements, &statement_locations)
                        };
                        Arc::new(plans)
                    },
                )
                .map_err(|error| Arc::clone(*error))
        })
        .or_else(|| explain_absent.then(|| Ok(Arc::default())));
    let locs = (!statement_locations.is_empty()).then_some(statement_locations.as_slice());
    let schema = schema_selected.then(|| {
        parsed
            .as_ref()
            .map(|parsed| schema::project(path, source.as_ref().unwrap(), parsed, locs, plan))
            .map_err(|error| Arc::clone(*error))
    });
    let statements = dml_selected.then(|| {
        parsed
            .as_ref()
            .map(
                |Parsed {
                     statements,
                     functions,
                     failures,
                     failed,
                     prepared,
                     statement_sources,
                     statement_complete,
                 }| {
                    let mut value =
                        crate::statements::extract_from_parsed_with_recovered_placeholders(
                            source.as_ref().unwrap(),
                            prepared,
                            statements,
                            *failed && !complete_utility_recovery,
                            plan.postgres_bounds,
                            None,
                            crate::statements::StatementPolicySources {
                                bind_values: Default::default(),
                                tokens: Some(statement_sources),
                                statement_locations: locs,
                                recovery_failures: failures,
                                schema: schema
                                    .as_ref()
                                    .and_then(|entry| entry.as_ref().ok())
                                    .map(std::sync::Arc::as_ref),
                                functions,
                                collect_lock_inventory: plan.postgres_lock_inventory,
                                sql_batch: false,
                                collect_json_writes: plan.postgres_json_writes,
                                collect_duplicate_keyed_lookups: plan
                                    .postgres_duplicate_keyed_lookups,
                                collect_lookup_steps: false,
                                collect_view_uses: plan.postgres_view_uses,
                                collect_grouping: plan.postgres_grouping,
                                statement_complete: statement_complete.as_deref(),
                                collect_resolved_queries: plan.postgres_resolved_queries,
                                collect_index_probes: plan.postgres_index_probes,
                                collect_body_bounds: plan.postgres_body_bounds,
                                share_lock_writes: false,
                                redundant_prelocks: false,
                                ..Default::default()
                            },
                        );
                    value.no_complete_statements = no_complete_statements;
                    let mut combined: Vec<_> = failures
                        .iter()
                        .filter(|f| f.statement_unanalyzable)
                        .cloned()
                        .collect();
                    if !value.parse_failures.is_empty() {
                        combined.extend(value.parse_failures);
                        combined.sort_by_key(|f| (f.line, f.column));
                    }
                    value.parse_failures = combined;
                    if plan.postgres_lock_inventory {
                        value.project_routine_locks(source.as_ref().unwrap(), prepared.tokens());
                    }
                    value.path = path.to_path_buf();
                    Arc::new(vec![value])
                },
            )
            .map_err(|error| Arc::clone(*error))
    });
    (
        path.to_path_buf(),
        schema,
        statements,
        write_plans,
        ratchet_file,
    )
}
