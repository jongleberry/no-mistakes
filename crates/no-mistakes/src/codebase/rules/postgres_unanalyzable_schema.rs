use crate::codebase::check_facts::CheckFactMap;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub const RULE_IDS: &[&str] = &[
    "postgres-constraint-validate",
    "postgres-fk-index",
    "postgres-generated-column-predicates",
    "postgres-idempotent-insert",
    "postgres-identifier-length",
    "postgres-no-add-column",
    "postgres-no-generated-column-writes",
    "postgres-redundant-index",
    "postgres-require-fk-on-delete",
    "postgres-require-named-constraints",
    "postgres-sql-statement-policy",
];

pub const PARSE_DIRECTIVE: &str = "postgres-unparseable-sql";

pub(crate) fn uses_ddl_projection(rule_id: &str) -> bool {
    matches!(
        rule_id,
        "postgres-constraint-validate"
            | "postgres-fk-index"
            | "postgres-identifier-length"
            | "postgres-no-add-column"
            | "postgres-redundant-index"
            | "postgres-require-fk-on-delete"
            | "postgres-require-named-constraints"
    )
}

pub fn parse_gap(finding: &RuleFinding) -> Option<(&str, &str)> {
    let head = finding.target.as_deref()?;
    if !RULE_IDS.contains(&finding.rule.as_str()) || !finding.message.contains("SQL statement `") {
        return None;
    }
    let generated = format!(
        "{}:{}: SQL statement `{head}` could not be analyzed for {} (unsupported or unparseable SQL). For an intentional statement, use `-- no-mistakes-disable-next-line {}: reason`, or set options.unanalyzable to advise or ignore",
        finding.file, finding.line, finding.rule, finding.rule
    );
    let prefix = finding.message.strip_suffix(&generated)?;
    Some((head, prefix))
}

pub fn diagnostics(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: &CheckFactMap,
) -> Result<AnalysisDiagnostics> {
    (super::rule_set::postgres().unanalyzable_schema_diagnostics)(root, config, files, facts)
}
