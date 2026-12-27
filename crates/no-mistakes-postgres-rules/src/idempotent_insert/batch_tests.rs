use super::{compile_options, BatchPolicyOptions, BatchReport, Options, SqlInput};
use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_rule_kernel::disable_comments::{matching_disable_directive, DisableDirective};
use no_mistakes_rule_kernel::suppression::SuppressionIndex;
use serde_json::json;

fn empty_complete_catalog() -> SchemaCatalog {
    SchemaCatalog::from_json_value(
        "<test>",
        json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "items": {
                    "relationKind": "table",
                    "columns": {
                        "id": { "dataType": "integer", "nullable": false, "ordinalPosition": 1, "defaultExpression": null, "generated": null, "generatedExpression": null }
                    },
                    "primaryKey": { "name": "items_pkey", "columns": ["id"], "deferrable": false },
                    "foreignKeys": {},
                    "checkConstraints": {},
                    "uniqueConstraints": {},
                    "indexes": {},
                    "triggers": {}
                }
            },
            "functions": {},
            "enums": {},
            "views": {},
            "extensions": {}
        }),
    )
    .unwrap()
}

struct Lines(String);

impl SuppressionIndex for Lines {
    fn matching(&self, rule: &str, line: Option<u32>, _: bool) -> Option<DisableDirective> {
        matching_disable_directive(&self.0, line, rule)
    }
}

fn evaluate_sql_batch(
    inputs: &[SqlInput],
    catalog: &SchemaCatalog,
    options: &BatchPolicyOptions,
) -> anyhow::Result<BatchReport> {
    super::evaluate_sql_batch(inputs, catalog, options, |sql| Lines(sql.to_owned()))
}

#[test]
fn compile_options_validates_schema_catalog_path() {
    assert!(compile_options(&Options::default())
        .unwrap()
        .schema_catalog_path
        .is_none());
    let valid = compile_options(&Options {
        schema_catalog_path: Some(" db/schema.json ".into()),
        ..Options::default()
    })
    .unwrap();
    assert_eq!(valid.schema_catalog_path.as_deref(), Some("db/schema.json"));

    let empty_err = compile_options(&Options {
        schema_catalog_path: Some("   ".into()),
        ..Options::default()
    })
    .err()
    .unwrap()
    .to_string();
    assert!(empty_err.contains("must not be empty"), "{empty_err}");

    assert!(compile_options(&Options {
        schema_catalog_path: Some("../outside.json".into()),
        ..Options::default()
    })
    .is_err());
}

#[test]
fn evaluate_sql_batch_handles_suppressions_and_legacy_unanalyzable_sql() {
    let catalog = empty_complete_catalog();
    let suppressed = evaluate_sql_batch(
        &[SqlInput {
            file_name: "001.sql".into(),
            sql: "-- no-mistakes-disable-next-line postgres-idempotent-insert: backfill\nINSERT INTO items (id) VALUES (1);".into(),
        }],
        &catalog,
        &BatchPolicyOptions::default(),
    )
    .unwrap();
    assert!(suppressed.findings.is_empty());

    for (mode, expected_findings, expected_advisories) in [
        ("fail", 2, 0),
        ("report", 2, 0),
        ("advise", 0, 1),
        ("ignore", 0, 0),
    ] {
        let report = evaluate_sql_batch(
            &[SqlInput {
                file_name: "bad.sql".into(),
                sql: "INSERT INTO items VALUES (;".into(),
            }],
            &catalog,
            &BatchPolicyOptions {
                unanalyzable_sql: Some(mode.into()),
                ..BatchPolicyOptions::default()
            },
        )
        .unwrap();
        assert_eq!(report.diagnostics.len(), 1);
        assert_eq!(report.findings.len(), expected_findings, "mode={mode}");
        assert_eq!(report.advisories.len(), expected_advisories, "mode={mode}");
    }

    let bad_mode = evaluate_sql_batch(
        &[],
        &catalog,
        &BatchPolicyOptions {
            unanalyzable_sql: Some("invalid".into()),
            ..BatchPolicyOptions::default()
        },
    )
    .unwrap_err()
    .to_string();
    assert!(bad_mode.contains("unanalyzableSql"), "{bad_mode}");
}

#[test]
fn evaluate_sql_batch_distinguishes_clean_do_execute_from_malformed_inner_execute() {
    let catalog = empty_complete_catalog();
    let clean = evaluate_sql_batch(
        &[SqlInput {
            file_name: "do_clean.sql".into(),
            sql: "DO $$\nBEGIN\n  EXECUTE 'INSERT INTO items (id) VALUES (1) ON CONFLICT (id) DO NOTHING';\nEND\n$$;".into(),
        }],
        &catalog,
        &BatchPolicyOptions::default(),
    )
    .unwrap();
    assert!(clean.findings.is_empty(), "{clean:?}");
    assert!(clean.diagnostics.is_empty(), "{clean:?}");

    let malformed_inner = evaluate_sql_batch(
        &[SqlInput {
            file_name: "do_bad.sql".into(),
            sql: "DO $$\nBEGIN\n  EXECUTE 'INSERT INTO items VALUES (';\nEND\n$$;".into(),
        }],
        &catalog,
        &BatchPolicyOptions::default(),
    )
    .unwrap();
    assert_eq!(malformed_inner.diagnostics.len(), 1, "{malformed_inner:?}");
    assert!(malformed_inner.diagnostics[0].procedural_body);
    assert_eq!(malformed_inner.diagnostics[0].line, 3);
    assert_eq!(malformed_inner.findings.len(), 1, "{malformed_inner:?}");
    assert_eq!(malformed_inner.advisories.len(), 1, "{malformed_inner:?}");

    let dynamic_format = evaluate_sql_batch(
        &[SqlInput {
            file_name: "do_format.sql".into(),
            sql: "DO $$\nBEGIN\n  EXECUTE format('INSERT INTO %I (id) VALUES (1)', 'items');\nEND\n$$;".into(),
        }],
        &catalog,
        &BatchPolicyOptions::default(),
    )
    .unwrap();
    assert_eq!(dynamic_format.diagnostics.len(), 1, "{dynamic_format:?}");
    assert!(dynamic_format.diagnostics[0].procedural_body);
    assert_eq!(dynamic_format.findings.len(), 1, "{dynamic_format:?}");

    let dynamic_concat = evaluate_sql_batch(
        &[SqlInput {
            file_name: "do_concat.sql".into(),
            sql: "DO $$\nBEGIN\n  EXECUTE 'INSERT INTO ' || 'items (id) VALUES (1)';\nEND\n$$;"
                .into(),
        }],
        &catalog,
        &BatchPolicyOptions::default(),
    )
    .unwrap();
    assert_eq!(dynamic_concat.diagnostics.len(), 1, "{dynamic_concat:?}");
    assert!(dynamic_concat.diagnostics[0].procedural_body);
    assert_eq!(dynamic_concat.advisories.len(), 1, "{dynamic_concat:?}");
}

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
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-fk-index/fixture/rollback-gaps/m/001.sql");
    let report = evaluate_sql_batch(
        &[SqlInput {
            file_name: "001.sql".into(),
            sql: std::fs::read_to_string(path).unwrap(),
        }],
        &empty_complete_catalog(),
        &BatchPolicyOptions::default(),
    )
    .unwrap();
    let lines: Vec<_> = report.diagnostics.iter().map(|gap| gap.line).collect();
    assert_eq!(lines, [4, 5], "{report:?}");
}
