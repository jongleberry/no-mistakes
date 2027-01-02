// no-mistakes-disable-file test-correspondence: these end-to-end snapshots run the compiled CLI across four PostgreSQL rules and both SQL input paths.
use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

fn sites<'a>(report: &'a serde_json::Value, key: &str) -> Vec<(&'a str, u64, &'a str)> {
    let mut out: Vec<_> = report[key]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            (
                entry["file"].as_str().unwrap(),
                entry["line"].as_u64().unwrap(),
                entry["target"].as_str().unwrap(),
            )
        })
        .collect();
    out.sort_unstable();
    out
}

#[test]
fn postgres_no_offset_explain_unknown_option_snapshot() {
    let root = rules_path("postgres-no-offset", "fixture", "explain-unknown-option");
    let reports = assert_saved_fixture_report(
        "postgres_no_offset_explain_unknown_option",
        &[("on", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    assert_eq!(reports["on"]["exitCode"], 1);
    let report = &reports["on"]["report"];
    assert_eq!(report["warnings"], serde_json::json!([]));
    assert_eq!(report["advisories"], serde_json::json!([]));
    assert_eq!(
        sites(report, "rules"),
        [
            ("q.ts", 2, "unanalyzable"),
            ("q.ts", 3, "unanalyzable"),
            ("queries.sql", 1, "unanalyzable"),
            ("queries.sql", 2, "unanalyzable"),
        ]
    );
}

#[test]
fn postgres_explain_write_rollback_embedded_explain_analyse_snapshot() {
    let root = rules_path(
        "postgres-explain-write-rollback",
        "fixture",
        "embedded-explain-analyse",
    );
    let reports = assert_saved_fixture_report(
        "postgres_explain_write_rollback_embedded_explain_analyse",
        &[("on", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    assert_eq!(reports["on"]["exitCode"], 1);
    let report = &reports["on"]["report"];
    assert_eq!(report["warnings"], serde_json::json!([]));
    assert_eq!(
        sites(report, "rules"),
        [
            ("q.ts", 2, "DELETE"),
            ("q.ts", 3, "DELETE"),
            ("queries.sql", 1, "DELETE"),
            ("queries.sql", 2, "DELETE"),
        ]
    );
    assert_eq!(
        sites(report, "advisories"),
        [
            ("q.ts", 5, "unanalyzable"),
            ("queries.sql", 4, "unanalyzable"),
        ]
    );
}

#[test]
fn postgres_no_generated_column_writes_explain_unknown_option_snapshot() {
    let root = rules_path(
        "postgres-no-generated-column-writes",
        "unit-fixture",
        "explain-unknown-option",
    );
    let reports = assert_saved_fixture_report(
        "postgres_no_generated_column_writes_explain_unknown_option",
        &[("on", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    assert_eq!(reports["on"]["exitCode"], 1);
    let report = &reports["on"]["report"];
    assert_eq!(report["warnings"], serde_json::json!([]));
    assert_eq!(report["advisories"], serde_json::json!([]));
    assert_eq!(
        sites(report, "rules"),
        [
            ("q.ts", 2, "unanalyzable"),
            ("q.ts", 3, "unanalyzable"),
            ("writes.sql", 1, "EXPLAIN"),
            ("writes.sql", 2, "EXPLAIN"),
        ]
    );
}

#[test]
fn postgres_json_relation_ids_explain_unknown_option_snapshot() {
    let root = rules_path(
        "postgres-json-relation-ids",
        "fixture",
        "explain-unknown-option",
    );
    let reports = assert_saved_fixture_report(
        "postgres_json_relation_ids_explain_unknown_option",
        &[("on", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    assert_eq!(reports["on"]["exitCode"], 0);
    let report = &reports["on"]["report"];
    assert_eq!(report["warnings"], serde_json::json!([]));
    assert_eq!(report["rules"], serde_json::json!([]));
    assert_eq!(
        sites(report, "advisories"),
        [
            ("q.ts", 2, "unanalyzable"),
            ("q.ts", 3, "unanalyzable"),
            ("queries.sql", 1, "unanalyzable"),
            ("queries.sql", 2, "unanalyzable"),
        ]
    );
}
