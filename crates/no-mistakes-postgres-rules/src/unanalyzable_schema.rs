//! Diagnose unsupported migration syntax over prepared schema facts.
use no_mistakes_postgres_engine::{unanalyzable_schema::statements_with_gaps, SqlSchemaFileFacts};
use no_mistakes_rule_kernel::{
    file_diagnostics::{AnalysisDiagnostics, Unanalyzable},
    finding::RuleFinding,
};

pub use no_mistakes_rule_kernel::postgres_unanalyzable_schema::{
    diagnostic, parse_gap, uses_ddl_projection, PARSE_DIRECTIVE, RULE_IDS,
};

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
        matches!(
            rule_id,
            "postgres-generated-column-predicates" | "postgres-table-shape"
        ),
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
