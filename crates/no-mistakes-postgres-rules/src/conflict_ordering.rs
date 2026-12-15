use no_mistakes_postgres_engine::{
    embedded::recovered_sql_needs_insert_check, EmbeddedSqlCall, SqlStatementFileFacts,
};

pub mod analysis;
pub mod exact;
pub mod gate;
mod substitute;
pub mod verdicts;

pub const RULE_ID: &str = "postgres-conflict-ordering";

pub fn requires_check(sql: &str, statement: Option<&SqlStatementFileFacts>) -> bool {
    let has_prepared_conflict = statement
        .and_then(|statement| statement.variant_locations.as_ref())
        .is_some_and(|locations| {
            !locations.conflicts.is_empty() || locations.conflict_failure_overlaps
        });
    // A data-modifying CTE can execute INSERT while its outer statement
    // is SELECT; a failed SELECT prefix can also precede a broken INSERT.
    // Both prepared conflict facts still require this policy.
    let missing_conflict = statement.is_none() && analysis::contains_insert_conflict(sql);
    recovered_sql_needs_insert_check(Some(sql)) || has_prepared_conflict || missing_conflict
}

// Report once on a non-exempt INSERT preview; cheap guards precede variant scans.
pub fn should_report_residual(
    fail_unanalyzable: bool,
    already_reported: bool,
    original: &EmbeddedSqlCall,
    projected: &EmbeddedSqlCall,
) -> bool {
    fail_unanalyzable
        && !already_reported
        && original.variants_truncated()
        && recovered_sql_needs_insert_check(projected.sql_text.as_deref())
}
