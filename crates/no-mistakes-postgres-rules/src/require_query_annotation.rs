//! Leading annotation checks over prepared executor calls.
use no_mistakes_postgres_engine::{EmbeddedSqlCall, SqlVerdictStatus};
use no_mistakes_postgres_sql::sql_requires_query_annotation;
use no_mistakes_rule_kernel::finding::RuleFinding;

mod classify;
mod evaluate;
pub use evaluate::{evaluate, AnnotationVerdict};
#[cfg(test)]
mod tests;

pub const RULE_ID: &str = "postgres-require-query-annotation";

pub fn findings_for_call(file: &str, call: &EmbeddedSqlCall) -> Vec<RuleFinding> {
    let Some(sql) = call.sql_text.as_deref() else {
        return Vec::new();
    };
    if !sql_requires_query_annotation(sql) {
        return Vec::new();
    }
    vec![missing_annotation_finding(file, call.line)]
}

pub fn missing_annotation_finding(file: &str, line: u32) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line: line as usize,
        message: format!("{file}:{line}: query execution must start with a /* name */ annotation"),
        import: None,
        target: Some("annotation".to_string()),
    }
}

pub fn head_status(visible: bool, definite_violation: bool) -> SqlVerdictStatus {
    if visible {
        SqlVerdictStatus::ProvenClear
    } else if definite_violation {
        SqlVerdictStatus::Violation
    } else {
        SqlVerdictStatus::Abstain
    }
}
