use super::RULE_ID;
pub use no_mistakes_postgres_engine::sql_statement_policy::{
    compile_exempt_calls, RawSqlExemptCall,
};
use no_mistakes_rule_kernel::finding::RuleFinding;

pub fn raw_sql_literal_finding(file: &str, line: usize) -> RuleFinding {
    let line = line.max(1);
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.into(),
        file: file.into(),
        line,
        message: format!(
            "{file}:{line}: raw SQL literal is not allowed in files matching this rule; move SQL into a dedicated helper or exempt the call"
        ),
        import: None,
        target: Some("raw-sql-literal".into()),
    }
}
