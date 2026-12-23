use super::{project_calls, EmbeddedSqlKind, ExecutedPostgresSql};
use crate::{extract_embedded_sql_from_source, EmbeddedSqlOptions};
fn extract(name: &str) -> Vec<ExecutedPostgresSql> {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/embedded")
        .join(name);
    let source = std::fs::read_to_string(path).unwrap();
    let options = EmbeddedSqlOptions::configured("@example/db", &[]);
    let facts = extract_embedded_sql_from_source(std::path::Path::new(name), &source, &options);
    project_calls(name, facts.calls)
}

#[test]
fn supplied_sql_reports_retained_variants_as_incomplete_when_the_site_is_truncated() {
    let statements = extract("variants-append-breadth.ts");
    assert_eq!(statements.len(), 39);
    // Every explored alternative is concrete, but none proves the site exhaustive.
    for statement in &statements[..37] {
        assert!(statement.sql_text.is_some());
        assert!(!statement.complete);
        assert!(!statement.only_value_placeholders);
        assert_eq!(statement.kind, EmbeddedSqlKind::Dynamic);
        assert_eq!(
            statement.incomplete_reason.as_deref(),
            Some("sql-variants-truncated")
        );
    }
    for statement in &statements[37..] {
        assert!(statement.complete);
        assert_eq!(statement.kind, EmbeddedSqlKind::Composed);
        assert_eq!(statement.incomplete_reason, None);
    }
}

#[test]
fn supplied_sql_does_not_claim_loop_exploration_is_exhaustive() {
    let statements = extract("variants-append-loops.ts");
    assert_eq!(statements.len(), 11);
    assert!(statements[..10].iter().all(|statement| !statement.complete
        && !statement.only_value_placeholders
        && statement.kind == EmbeddedSqlKind::Dynamic
        && statement.incomplete_reason.as_deref() == Some("sql-variants-truncated")));
    let unchanged = &statements[10];
    assert_eq!(unchanged.sql_text.as_deref(), Some("SELECT 6"));
    assert!(unchanged.complete);
    assert!(!unchanged.only_value_placeholders);
    assert_eq!(unchanged.kind, EmbeddedSqlKind::ImmutableLocal);
    assert_eq!(unchanged.incomplete_reason, None);
}

#[test]
fn value_bind_provenance_rejects_missing_or_misaligned_positions() {
    for (text, positions) in [
        (None, vec![(1, 1)]),
        (Some("$1"), vec![]),
        (Some("$1"), vec![(2, 1)]),
        (Some("sql_placeholder_1"), vec![(1, 1)]),
        (Some("$1\nsql_placeholder_2"), vec![(1, 1), (2, 1)]),
    ] {
        assert!(!super::only_value_binds(text, &positions));
    }
    assert!(super::only_value_binds(Some("SELECT\n$1"), &[(2, 1)]));
}

#[test]
fn generated_value_binds_preserve_parseable_shape_without_claiming_concrete_values() {
    let statements = extract("parameterized-bind-heads.ts");
    assert_eq!(statements.len(), 3, "{statements:?}");
    for statement in &statements[..2] {
        assert!(!statement.complete, "{statement:?}");
        assert!(statement.only_value_placeholders, "{statement:?}");
        assert_eq!(statement.incomplete_reason, None, "{statement:?}");
    }
    assert_eq!(
        statements[0].sql_text.as_deref(),
        Some("SELECT $1, $2 FROM generate_series(1, $3) LIMIT $4")
    );
    assert_eq!(
        statements[1].sql_text.as_deref(),
        Some("SELECT $1 WHERE $2 = $3")
    );
    assert!(!statements[2].complete);
    assert!(!statements[2].only_value_placeholders);
}

#[test]
fn every_row_says_whether_it_reads_or_writes() {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/executed-source/access.ts");
    let source = std::fs::read_to_string(path).unwrap();
    let options = EmbeddedSqlOptions::configured("@fixture/db", &[]).with_trusted_sql_tags(&[
        crate::TrustedSqlTag {
            module: "@fixture/sql".into(),
            name: "sql".into(),
        },
    ]);
    let file = std::path::Path::new("access.ts");
    let facts = extract_embedded_sql_from_source(file, &source, &options);
    let rows: Vec<_> = project_calls("access.ts", facts.calls)
        .into_iter()
        .map(|row| {
            (
                row.line,
                serde_json::to_value(row.access).unwrap(),
                row.sql_text,
            )
        })
        .map(|(line, access, sql)| format!("{line} {} {sql:?}", access.as_str().unwrap()))
        .collect();
    let expected = [
        r#"9 read Some("/* listItems */ SELECT sql_placeholder_1 FROM items")"#,
        r#"12 read Some("/* listNames */ SELECT name FROM items")"#,
        r#"15 unknown Some("/* listChanged */ WITH sql_placeholder_1 SELECT id FROM changed")"#,
        r#"18 read Some("/* listRecent */ WITH changed AS (SELECT id FROM items) SELECT id FROM changed")"#,
        r#"23 write Some("/* touchItems */ UPDATE items SET ")"#,
        r#"26 write Some("/* touchNames */ UPDATE items SET name = sql_placeholder_1")"#,
        r#"29 write Some("DELETE FROM items")"#,
        r#"29 read Some("SELECT id FROM items")"#,
        "32 unknown None",
        r#"35 read Some("/* listOwned */ WITH recent AS (SELECT id FROM items WHERE owner_id = sql_placeholder_1) SELECT id FROM recent")"#,
        r#"38 read Some("/* listShared */ WITH owned AS (SELECT id FROM items WHERE owner_id = sql_placeholder_1), shared AS (SELECT id FROM items WHERE team_id = sql_placeholder_2) SELECT id FROM owned UNION SELECT id FROM shared")"#,
        r#"43 read Some("/* listOwnedSorted */ WITH recent AS (SELECT id FROM items WHERE owner_id = sql_placeholder_1) SELECT id FROM recent ORDER BY ")"#,
    ];
    assert_eq!(rows, expected);
}
