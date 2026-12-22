//! Report executed writes separately from scripts with uncertain transaction state.
use no_mistakes_postgres_engine::explain_write_rollback::ExplainWriteRollbackFile;
use no_mistakes_rule_kernel::finding::RuleFinding;

mod compile;
mod embedded;
mod embedded_helpers;
pub use compile::{validate_options, CompiledOptions, Options, RollbackHelperOption};
pub use embedded::evaluate_embedded;

pub const RULE_ID: &str = "postgres-explain-write-rollback";

pub fn evaluate(
    file: &str,
    file_facts: &ExplainWriteRollbackFile,
    findings: &mut Vec<RuleFinding>,
    unanalyzable: &mut Vec<RuleFinding>,
) {
    for plan in &file_facts.writes {
        let line = plan.location.line as usize;
        let column = plan.location.column;
        let kind = plan.kind;
        let outcome = if plan.autocommit {
            "with autocommit enabled"
        } else {
            "inside a transaction that commits"
        };
        findings.push(RuleFinding {
            rule: RULE_ID.to_owned(),
            file: file.to_owned(),
            line,
            message: format!(
                "{file}:{line}:{column}: EXPLAIN ANALYZE executes {kind} {outcome}. Run this write plan inside a transaction ending with ROLLBACK, or remove ANALYZE to inspect the plan without executing the write."
            ),
            import: None,
            target: Some(kind.to_owned()),
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        });
    }
    for item in &file_facts.unanalyzable {
        let line = item.location.line.max(1) as usize;
        let column = item.location.column.max(1);
        unanalyzable.push(RuleFinding {
            rule: RULE_ID.to_owned(),
            file: file.to_owned(),
            line,
            message: format!(
                "{file}:{line}:{column}: cannot verify {RULE_ID} ({}). Fix the script so its SQL and transaction state can be statically analyzed, suppress with `-- no-mistakes-disable-next-line {RULE_ID}: reason`, or set options.unanalyzable to advise or ignore.",
                item.reason
            ),
            import: None,
            target: Some("unanalyzable".to_owned()),
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        });
    }
}
