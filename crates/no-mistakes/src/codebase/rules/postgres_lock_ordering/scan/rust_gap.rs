use super::RULE_ID;
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::{SqlObligationVerdict, SqlVerdictStatus};
use no_mistakes_postgres_rules::lock_ordering::CompiledOptions;
use std::path::Path;

/// A selected Rust SQLx file whose SQL facts are missing, or whose source did
/// not parse, cannot be checked. `unanalyzableSql` decides what that costs, as
/// it does for dynamic SQL: `fail` (default) reports an error, `advise` records
/// an advisory and `ignore` drops it. Returns whether the file was a gap, so
/// the caller skips it.
pub(super) fn handle(
    facts: &dyn SqlFactContext,
    path: &Path,
    opts: &CompiledOptions,
    rel: &str,
    findings: &mut crate::codebase::rules::PostgresFindings,
) -> bool {
    let prepared = facts.prepared();
    let missing = prepared.embedded_sql(path, &opts.embedded).is_err();
    let failed = prepared
        .postgres()
        .embedded_parse_failures
        .iter()
        .any(|failure| failure.path == path);
    if !(missing || failed) {
        return false;
    }
    if opts.fail_unanalyzable {
        findings.push(no_mistakes_rule_kernel::finding::RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.to_string(),
            file: rel.to_string(),
            line: 1,
            message: format!(
                "{rel} is a selected Rust SQLx file and could not be analyzed for lock ordering: its SQL facts were not prepared or its source did not parse."
            ),
            import: None,
            target: Some("unanalyzable".to_string()),
        });
    } else if opts.advise_unanalyzable {
        facts.record_sql_advisory(SqlObligationVerdict {
            profile: opts.embedded.clone(),
            rule: RULE_ID.to_string(),
            application: None,
            subcheck: "rust-source".to_string(),
            file: rel.to_string(),
            span: (0, 0),
            status: SqlVerdictStatus::Abstain,
            advisory: true,
            evidence: None,
            known_prefix: None,
            helper_lines: Vec::new(),
            residual_reasons: vec!["rust-source-not-analyzed".to_string()],
        });
    }
    true
}
