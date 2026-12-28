use no_mistakes::codebase::postgres::{
    extract_executed_postgres_sql, extract_executed_postgres_sql_with_imports, EmbeddedSqlOptions,
    ExecutedPostgresSource, ExecutedPostgresSql, TrustedSqlTag,
};
use no_mistakes::postgres_lock_inventory::{run, PostgresLockInventoryOptions};
use std::path::PathBuf;

fn extract(name: &str) -> Vec<ExecutedPostgresSql> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/executed-source")
        .join(name);
    extract_executed_postgres_sql_with_imports(
        &[ExecutedPostgresSource {
            file_name: name.into(),
            source: std::fs::read_to_string(path).unwrap(),
        }],
        &EmbeddedSqlOptions::configured("@example/db", &[]).with_trusted_sql_tags(&[
            TrustedSqlTag {
                module: "@example/db".into(),
                name: "sql".into(),
            },
        ]),
        &[],
    )
    .unwrap()
}

#[test]
fn branch_returned_containers_and_callable_cycles_retain_entrypoints() {
    let rows = extract("control-flow-returned-entrypoint-wrappers.ts");
    assert_eq!(rows.len(), 3, "{rows:?}");
    for annotation in ["returns/array", "returns/record", "returns/cycle"] {
        let row = rows
            .iter()
            .find(|row| row.annotation.as_deref() == Some(annotation))
            .unwrap();
        assert!(row.complete && !row.only_value_placeholders, "{row:?}");
        assert!(row.incomplete_reason.is_none(), "{row:?}");
        let statements =
            no_mistakes::codebase::postgres::parse_postgres_sql(row.sql_text.as_ref().unwrap())
                .unwrap();
        // A complete statement remains modifying even when it starts with SELECT.
        assert!(
            matches!(
                statements.as_slice(),
                [
                    sqlparser::ast::Statement::Query(_),
                    sqlparser::ast::Statement::Delete(_)
                ]
            ),
            "{row:?}"
        );
    }
}

#[test]
fn unsupported_returned_shapes_remain_incomplete() {
    let rows = extract("control-flow-returned-entrypoint-unsupported.ts");
    assert_eq!(rows.len(), 3, "{rows:?}");
    let actual = rows
        .iter()
        .map(|row| {
            assert!(!row.complete && !row.only_value_placeholders, "{row:?}");
            assert_eq!(
                row.kind,
                no_mistakes::codebase::postgres::EmbeddedSqlKind::Dynamic,
                "{row:?}"
            );
            (
                row.line,
                row.annotation.as_deref(),
                row.sql_text.as_deref(),
                row.incomplete_reason.as_deref(),
            )
        })
        .collect::<Vec<_>>();
    // Unknown repetition retains zero/one samples, never a complete loop result.
    assert_eq!(
        actual,
        vec![
            (5, None, None, Some("untrusted-array-intrinsics")),
            (
                10,
                Some("returns/unsupported"),
                Some("/* returns/unsupported */ SELECT 7"),
                Some("sql-variants-truncated"),
            ),
            (
                10,
                Some("returns/unsupported"),
                Some("/* returns/unsupported */ SELECT 7; DELETE FROM records"),
                Some("sql-variants-truncated"),
            ),
        ]
    );
}

#[test]
fn discarded_branch_returns_preserve_contextual_callback_invocations() {
    let rows = extract("control-flow-returned-entrypoint-static-branches.ts");
    assert_eq!(rows.len(), 2, "{rows:?}");
    let contextual = rows.iter().find(|row| row.line == 2).unwrap();
    assert!(
        contextual.complete && !contextual.only_value_placeholders,
        "{contextual:?}"
    );
    assert_eq!(contextual.annotation.as_deref(), Some("returns/contextual"));
    assert!(contextual.incomplete_reason.is_none(), "{contextual:?}");
    assert_eq!(
        contextual.kind,
        no_mistakes::codebase::postgres::EmbeddedSqlKind::Composed
    );
    assert_eq!(
        contextual.sql_text.as_deref(),
        Some("/* returns/contextual */ SELECT 8")
    );
    let selected = rows.iter().find(|row| row.line == 9).unwrap();
    assert!(selected.complete, "{selected:?}");
    assert_eq!(
        selected.sql_text.as_deref(),
        Some("/* returns/selected */ SELECT 9; DELETE FROM records")
    );
}

fn builder_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-lock-inventory/destructured-builder")
}

#[test]
fn destructured_builder_extraction() {
    let sources = ["load.ts", "helper.ts"].map(|name| ExecutedPostgresSource {
        file_name: name.to_owned(),
        source: std::fs::read_to_string(builder_root().join(name)).unwrap(),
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
        root: builder_root(),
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
        &[("builder", builder_root(), ".no-mistakes.yml".into())],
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
    for row in &rows {
        let expected = match row.line {
            22 => Some("/* inline */ SELECT 1"),
            35 => Some("SELECT 5"),
            27 | 31 | 39 | 43 | 47 | 51 | 56 => None,
            line => panic!("unexpected executor at {line}"),
        };
        assert_eq!(row.sql_text.as_deref(), expected, "{row:?}");
    }
}

#[test]
fn mixed_builder_fields_resolve_independently() {
    let root = builder_root().with_file_name("mixed-builder");
    let sources = ["load.ts", "helper.ts"].map(|name| ExecutedPostgresSource {
        file_name: name.to_owned(),
        source: std::fs::read_to_string(root.join(name)).unwrap(),
    });
    let options = EmbeddedSqlOptions::configured("db", &["read".into()]);
    for imports in [false, true] {
        let rows = if imports {
            extract_executed_postgres_sql_with_imports(&sources, &options, &[]).unwrap()
        } else {
            extract_executed_postgres_sql(&sources, &options).unwrap()
        };
        let actual: Vec<_> = rows
            .iter()
            .map(|row| (row.line, row.sql_text.as_deref()))
            .collect();
        assert_eq!(
            actual,
            [
                (25, Some("SELECT id FROM items FOR SHARE")),
                (27, Some("SELECT id FROM posts FOR SHARE")),
                (29, Some("SELECT id FROM users FOR SHARE")),
                (30, None),
                (32, Some("SELECT id FROM tags FOR SHARE")),
                (33, None),
                (
                    35,
                    imports.then_some("SELECT id FROM remote_items FOR SHARE")
                ),
                (41, None),
                (44, None),
                (54, None),
            ],
            "resolveImports={imports} {rows:?}"
        );
    }
}

#[test]
fn builder_effects_preserve_only_proven_queries() {
    let sources = [ExecutedPostgresSource {
        file_name: "builder-effects.ts".into(),
        source: include_str!("../../../fixtures/postgres-facts/executed-source/builder-effects.ts")
            .into(),
    }];
    let options = EmbeddedSqlOptions::configured("db", &["read".into()]);
    let local = extract_executed_postgres_sql(&sources, &options).unwrap();
    let imported = extract_executed_postgres_sql_with_imports(&sources, &options, &[]).unwrap();
    assert_eq!(imported[5].sql_text.as_deref(), Some("SELECT 5 FOR SHARE"));
    assert_eq!(local.len(), 11);
    assert_eq!(local[9].sql_text, None);
    assert_eq!(local[10].sql_text, None);
    assert_eq!(imported[8].sql_text.as_deref(), Some("SELECT 7"));
    assert_eq!(
        local[6].sql_text.as_deref(),
        Some("SELECT id FROM items WHERE state = $1 FOR UPDATE")
    );
    for call in local[..4].iter().chain(&imported[..3]) {
        assert_eq!(call.sql_text, None, "{call:?}");
        assert!(call.incomplete_reason.is_some(), "{call:?}");
    }
    // Only the import-aware evaluator follows the inner arrow.
    assert_eq!(imported[3].sql_text.as_deref(), Some("SELECT 4 FOR UPDATE"));
}
