use super::{empty_complete_catalog, evaluate_sql_batch, BatchPolicyOptions, SqlInput};

#[test]
fn evaluate_sql_batch_collects_both_malformed_schema_and_malformed_insert_diagnostics_under_advise()
{
    let catalog = empty_complete_catalog();
    let report = evaluate_sql_batch(
        &[SqlInput {
            file_name: "mixed_bad.sql".into(),
            sql: "CREATE TABLE broken_ddl (;\nINSERT INTO items VALUES (;\nDO $$\nBEGIN\n  EXECUTE format('INSERT INTO %I (id) VALUES (1)', 'items');\nEND\n$$;".into(),
        }],
        &catalog,
        &BatchPolicyOptions {
            unanalyzable: Some(no_mistakes_rule_kernel::file_diagnostics::Unanalyzable::Advise),
            ..BatchPolicyOptions::default()
        },
    )
    .unwrap();
    assert!(report.findings.is_empty(), "{report:?}");
    assert_eq!(report.advisories.len(), 2, "{report:?}");
    assert_eq!(report.diagnostics.len(), 3, "{report:?}");
    assert_eq!(report.diagnostics[0].line, 1);
    assert!(report.diagnostics[0].head.starts_with("CREATE TABLE"));
    assert_eq!(report.diagnostics[1].line, 2);
    assert!(report.diagnostics[1].head.starts_with("INSERT"));
    assert_eq!(report.diagnostics[2].line, 5);
    assert!(report.diagnostics[2].procedural_body);
}

#[test]
fn batch_keeps_rollback_parse_diagnostics_once_per_statement() {
    let report = evaluate_sql_batch(
        &[SqlInput {
            file_name: "001.sql".into(),
            sql: include_str!(
                "../../../../../test-cases/rules/postgres-fk-index/fixture/rollback-gaps/m/001.sql"
            )
            .into(),
        }],
        &empty_complete_catalog(),
        &BatchPolicyOptions::default(),
    )
    .unwrap();
    let lines: Vec<_> = report.diagnostics.iter().map(|gap| gap.line).collect();
    assert_eq!(lines, [4, 5], "{report:?}");
}
