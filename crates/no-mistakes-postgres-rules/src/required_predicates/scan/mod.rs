use super::CompiledOptions;
pub(super) mod catalog;
mod check;
pub(super) mod columns;
mod keys;
pub use keys::batch::{evaluate_matches, MatchBatch, MatchReport};
mod probes;
mod verdicts;
pub use catalog::catalog_findings;
pub use check::{needs_partition_facts, statement_findings, Finding};
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use verdicts::Obligations;

pub fn sql_finding(
    file: &str,
    line: usize,
    message: &str,
    target: Option<&str>,
    import: Option<String>,
) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: super::RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: format!("{file}:{line}: {message}"),
        import,
        target: target.map(ToOwned::to_owned),
    }
}
