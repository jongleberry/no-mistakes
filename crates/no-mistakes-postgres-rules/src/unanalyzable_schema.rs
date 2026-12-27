//! Diagnose unsupported migration syntax over prepared schema facts.
use no_mistakes_postgres_engine::{unanalyzable_schema::statements_with_gaps, SqlSchemaFileFacts};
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
    applied: Option<&std::collections::BTreeSet<(usize, usize)>>,
) {
    let file = if uses_ddl_projection(rule_id) {
        file.ddl_facts()
    } else {
        file
    };
    // Only generated-column replay models these moves. Keep the parser gap
    // for other checks and for unrelated statements on the same line.
    let writes = rule_id == "postgres-no-generated-column-writes";
    let moves = file
        .table_events
        .iter()
        .chain(file.rolled_back_table_events.iter().map(|(event, _)| event))
        .take_while(|_| writes && !file.unanalyzable_statements.is_empty())
        .filter(|event| {
            matches!(
                event,
                no_mistakes_postgres_engine::SqlTableSchemaEvent::SetSchema { .. }
            )
        })
        .map(|event| event.position())
        .collect::<std::collections::BTreeSet<_>>();
    let gaps = match rule_id {
        "postgres-identifier-length"
        | "postgres-sql-statement-policy"
        | "postgres-idempotent-insert" => file.script_gaps(),
        _ => &file.unanalyzable_statements,
    };
    for (line, head, advisory_by_default) in statements_with_gaps(
        file,
        gaps,
        rule_id == "postgres-generated-column-predicates",
        |site| moves.contains(&site) || applied.is_some_and(|sites| sites.contains(&site)),
    ) {
        let line = line.max(1);
        let policy = if advisory_by_default && !explicit_policy {
            Unanalyzable::Advise
        } else {
            policy
        };
        output.unanalyzable(
            policy,
            RuleFinding {
                causes: Vec::new(),
                rule: rule_id.to_owned(),
                file: rel.to_owned(),
                line,
                message: diagnostic(rel, line, head, rule_id),
                import: None,
                target: Some(head.to_owned()),
                uncovered_lines: Vec::new(),
            },
        );
    }
}

fn diagnostic(rel: &str, line: usize, head: &str, rule_id: &str) -> String {
    format!(
        "{rel}:{line}: SQL statement `{head}` could not be analyzed for {rule_id} (unsupported or unparseable SQL). For an intentional statement, use `-- no-mistakes-disable-next-line {rule_id}: reason`, or set options.unanalyzable to advise or ignore"
    )
}

/// Match the complete generated diagnostic, retaining a configured message
/// prefix. A rule may also report a real violation at this very same site.
pub fn parse_gap(finding: &RuleFinding) -> Option<(&str, &str)> {
    let head = finding.target.as_deref()?;
    if !RULE_IDS.contains(&finding.rule.as_str()) || !finding.message.contains("SQL statement `") {
        return None;
    }
    let generated = diagnostic(&finding.file, finding.line, head, &finding.rule);
    let prefix = finding.message.strip_suffix(&generated)?;
    Some((head, prefix))
}
