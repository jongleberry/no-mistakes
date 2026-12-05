use super::{CompiledOptions, RuleFinding, RULE_ID};
use crate::codebase::postgres::SqlSchemaFileFacts;
use crate::codebase::rules::PostgresFindings;

pub(super) fn collect(
    findings: &mut PostgresFindings,
    path: &str,
    file: &SqlSchemaFileFacts,
    options: &CompiledOptions,
) {
    if !options.single_statement_transactions {
        return;
    }
    findings.extend(file.single_statement_transactions.iter().map(|&line| RuleFinding {
        rule: RULE_ID.into(),
        file: path.into(),
        line,
        message: "This transaction wraps one already-atomic statement. Run it on its own to avoid extra transaction commands unless it needs an explicit transaction.".into(),
        import: None,
        target: Some("single-statement-transaction".into()),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }));
}
