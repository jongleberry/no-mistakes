//! Apply test isolation policy to prepared PostgreSQL operations.
use no_mistakes_postgres_engine::no_test_state_mutation::{operations, Operation};
use no_mistakes_postgres_sql::{statement_facts::SqlFactSite, SqlStatementFileFacts};
use no_mistakes_rule_kernel::finding::RuleFinding;

pub const RULE_ID: &str = "postgres-no-test-state-mutation";

fn mutations(facts: &SqlStatementFileFacts) -> impl Iterator<Item = (SqlFactSite, usize, &str)> {
    operations(facts).filter_map(|(site, line, operation)| {
        let name = match operation {
            Operation::Statement(kind) if banned_kind(kind) => kind,
            Operation::Setting("session_replication_role") => "session_replication_role",
            Operation::Sleep => "pg_sleep",
            _ => return None,
        };
        Some((site, line, name))
    })
}

pub fn violates(facts: &SqlStatementFileFacts) -> bool {
    mutations(facts).next().is_some()
}

pub fn evaluate(
    file: &str,
    facts: &SqlStatementFileFacts,
    mut emit: impl FnMut(SqlFactSite, RuleFinding),
) {
    for (site, line, operation) in mutations(facts) {
        emit(site, finding(file, line, operation));
    }
}

fn banned_kind(kind: &str) -> bool {
    if kind == "TRUNCATE" || kind == "ALTER SYSTEM" {
        return true;
    }
    let Some((verb, object)) = kind.split_once(' ') else {
        return false;
    };
    matches!(verb, "CREATE" | "ALTER" | "DROP")
        && matches!(
            object,
            "DATABASE"
                | "SCHEMA"
                | "TABLE"
                | "VIEW"
                | "MATERIALIZED VIEW"
                | "TRIGGER"
                | "FUNCTION"
                | "PROCEDURE"
                | "INDEX"
                | "TYPE"
        )
}

fn finding(file: &str, line: usize, operation: &str) -> RuleFinding {
    let line = line.max(1);
    RuleFinding {
        causes: Vec::new(),
        rule: RULE_ID.into(),
        file: file.into(),
        line,
        message: format!(
            "{file}:{line}: executed test SQL uses {operation}; keep tests isolated: run migrations before the suite or inject a throwing executor for failure tests"
        ),
        import: None,
        target: Some(operation.into()),
        uncovered_lines: Vec::new(),
    }
}

pub fn unknown(file: &str, line: usize) -> RuleFinding {
    let line = line.max(1);
    RuleFinding {
        causes: Vec::new(),
        rule: RULE_ID.into(),
        file: file.into(),
        line,
        message: format!(
            "{file}:{line}: executed test SQL is not statically recoverable, so database state mutation cannot be ruled out; pass a SQL literal or trusted tagged template"
        ),
        import: None,
        target: Some("unanalyzable-sql".into()),
        uncovered_lines: Vec::new(),
    }
}

#[cfg(test)]
mod tests;
