use no_mistakes::codebase::postgres::{
    extract_executed_postgres_sql, extract_executed_postgres_sql_with_imports, EmbeddedSqlOptions,
    ExecutedPostgresSource,
};
use no_mistakes::postgres_lock_inventory::{run, PostgresLockInventoryOptions};
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-lock-inventory/destructured-builder")
}

#[test]
fn destructured_builder_extraction() {
    let sources = ["load.ts", "helper.ts"].map(|name| ExecutedPostgresSource {
        file_name: name.to_owned(),
        source: std::fs::read_to_string(root().join(name)).unwrap(),
    });
    let options = EmbeddedSqlOptions::configured("db", &["read".into()]);
    for (imports, rows) in [
        (
            false,
            extract_executed_postgres_sql(&sources, &options).unwrap(),
        ),
        (
            true,
            extract_executed_postgres_sql_with_imports(&sources, &options, &[]).unwrap(),
        ),
    ] {
        assert_eq!(rows.len(), 15);
        let control = &rows[0];
        assert_eq!(
            control.sql_text.as_deref(),
            Some("/* listItems */ SELECT id FROM items LIMIT $1")
        );
        assert_eq!(control.annotation.as_deref(), Some("listItems"));
        assert!(control.only_value_placeholders);
        assert_eq!(serde_json::to_value(control.access).unwrap(), "read");
        for row in &rows {
            let expected = match row.line {
                43 | 47 | 51 | 55 | 62 => control.sql_text.as_deref(),
                59 => Some("/* nested */ SELECT id FROM items"),
                66 if imports => Some("/* imported */ SELECT id FROM items LIMIT $1"),
                70 if imports => Some("/* later */ SELECT id FROM items"),
                74 => Some("/* lock */ SELECT id FROM items FOR UPDATE"),
                75 => Some("/* second */ SELECT id FROM posts"),
                66 | 70 | 79 | 83 | 87 | 93 | 96 => None,
                line => panic!("unexpected executor at {line}"),
            };
            assert_eq!(
                row.sql_text.as_deref(),
                expected,
                "imports={imports} {row:?}"
            );
            assert_eq!(row.incomplete_reason.is_some(), expected.is_none());
            if let Some(text) = expected {
                assert_eq!(row.access, control.access);
                if expected == control.sql_text.as_deref() {
                    assert_eq!(row.annotation, control.annotation);
                }
                assert_eq!(row.only_value_placeholders, text.contains("$1"));
            } else {
                assert_eq!(row.annotation, None);
                assert_eq!(serde_json::to_value(row.access).unwrap(), "unknown");
            }
        }
    }
}

#[test]
fn destructured_builder_inventory() {
    let report = run(&PostgresLockInventoryOptions {
        root: root(),
        config: Some(".no-mistakes.yml".into()),
        write_baseline: false,
    })
    .unwrap();
    let json = serde_json::to_value(report).unwrap();
    let lines = |key: &str| {
        json[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["line"].as_u64().unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(lines("sites"), [24]);
    assert_eq!(json["sites"][0]["category"], "for-update");
    assert_eq!(lines("unanalyzed"), [66, 70, 79, 83, 87, 93, 96]);
}

#[test]
fn destructured_builder_check() {
    crate::check_json_snapshot::assert_saved_fixture(
        "destructured_builder",
        &[("builder", root(), ".no-mistakes.yml".into())],
    );
}

#[test]
fn destructured_builder_local_proof_requires_unique_static_fields() {
    let source = ExecutedPostgresSource {
        file_name: "object-builder-fields.ts".into(),
        source: include_str!(
            "../../../fixtures/postgres-facts/executed-source/object-builder-fields.ts"
        )
        .into(),
    };
    let options = EmbeddedSqlOptions::configured("db", &["read".into()]);
    let rows = extract_executed_postgres_sql(&[source], &options).unwrap();
    assert_eq!(rows.len(), 9);
    assert_eq!(rows[0].sql_text.as_deref(), Some("/* inline */ SELECT 1"));
    for row in &rows[1..] {
        assert_eq!(row.sql_text, None, "{row:?}");
    }
}
