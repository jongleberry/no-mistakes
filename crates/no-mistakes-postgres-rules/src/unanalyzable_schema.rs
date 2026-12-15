//! Diagnose unsupported migration syntax over prepared schema facts.
use no_mistakes_postgres_engine::{unanalyzable_schema::statements, SqlSchemaFileFacts};
use no_mistakes_rule_kernel::{
    file_diagnostics::{AnalysisDiagnostics, Unanalyzable},
    finding::RuleFinding,
};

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

pub fn append_diagnostics(
    file: &SqlSchemaFileFacts,
    rel: &str,
    rule_id: &str,
    policy: Unanalyzable,
    explicit_policy: bool,
    output: &mut AnalysisDiagnostics,
) {
    let file = if uses_ddl_projection(rule_id) {
        file.ddl_facts()
    } else {
        file
    };
    for (line, head, advisory_by_default) in
        statements(file, rule_id == "postgres-generated-column-predicates")
    {
        let line = line.max(1);
        let policy = if advisory_by_default && !explicit_policy {
            Unanalyzable::Advise
        } else {
            policy
        };
        output.unanalyzable(
            policy,
            RuleFinding { causes: Vec::new(),
                rule: rule_id.to_owned(),
                file: rel.to_owned(),
                line,
                message: format!(
                    "{rel}:{line}: SQL statement `{head}` could not be analyzed for {rule_id} (unsupported or unparseable SQL). For an intentional statement, use `-- no-mistakes-disable-next-line {rule_id}: reason`, or set options.unanalyzable to advise or ignore"
                ),
                import: None,
                target: Some(head.to_owned()),
                uncovered_lines: Vec::new(),
            },
        );
    }
}
