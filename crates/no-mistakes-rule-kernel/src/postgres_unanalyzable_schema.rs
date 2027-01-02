//! Shared rule IDs, DDL-projection check, and parse-gap formatting for
//! PostgreSQL unanalyzable-schema diagnostics.
use crate::finding::RuleFinding;

/// Rules that consume migration facts from the lenient SQL parser. Catalog
/// snapshot rules load JSONC and cannot contain a synthetic SQL marker.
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

pub fn uses_ddl_projection(rule_id: &str) -> bool {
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

pub fn diagnostic(rel: &str, line: usize, head: &str, rule_id: &str) -> String {
    let rewrite = if rule_id == "postgres-sql-statement-policy"
        && head
            .split_whitespace()
            .next()
            .is_some_and(|word| word.eq_ignore_ascii_case("EXECUTE"))
    {
        " Where possible, replace EXECUTE with a static statement for each SQL shape and bind runtime values separately."
    } else {
        ""
    };
    format!(
        "{rel}:{line}: SQL statement `{head}` could not be analyzed for {rule_id} (unsupported or unparseable SQL).{rewrite} For an intentional statement, use `-- no-mistakes-disable-next-line {rule_id}: reason`, or set options.unanalyzable to advise or ignore"
    )
}

/// Match the complete generated diagnostic, retaining a configured message
/// prefix. A rule may also report a real violation at this very same site.
pub fn parse_gap(finding: &RuleFinding) -> Option<(&str, &str)> {
    let head = finding.target.as_deref()?;
    if (finding.rule != "postgres-table-shape" && !RULE_IDS.contains(&finding.rule.as_str()))
        || !finding.message.contains("SQL statement `")
    {
        return None;
    }
    let generated = diagnostic(&finding.file, finding.line, head, &finding.rule);
    let prefix = finding.message.strip_suffix(&generated)?;
    Some((head, prefix))
}
