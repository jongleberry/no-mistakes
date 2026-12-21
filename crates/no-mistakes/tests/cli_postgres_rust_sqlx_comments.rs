use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

fn findings(report: &serde_json::Value) -> Vec<(String, u64, String)> {
    let mut found: Vec<_> = report["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            (
                finding["file"].as_str().unwrap().to_owned(),
                finding["line"].as_u64().unwrap(),
                finding["target"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    found.sort();
    found
}

#[test]
fn rust_sqlx_lock_reason_wrapped_statements_snapshot() {
    let root = rules_path("postgres-lock-reason", "fixture", "rust-sqlx-wrapped");
    let report = assert_saved_fixture_report(
        "postgres_lock_reason_rust_sqlx_wrapped",
        &[("reasons", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    // Every `_reasoned` layout has its comment above (or trailing) a wrapped
    // statement; only the `_bare` twins are reported.
    assert_eq!(
        findings(&report["reasons"]),
        [
            ("src/wrapped.rs".into(), 12, "for-update".into()),
            ("src/wrapped.rs".into(), 28, "helper".into()),
            ("src/wrapped.rs".into(), 43, "helper".into()),
            ("src/wrapped.rs".into(), 56, "for-update".into()),
            ("src/wrapped.rs".into(), 71, "helper".into()),
        ]
    );
}

#[test]
fn rust_sqlx_conflict_ordering_honors_comment_directive_snapshot() {
    let root = rules_path(
        "postgres-conflict-ordering",
        "fixture",
        "rust-sqlx-directive",
    );
    let report = assert_saved_fixture_report(
        "postgres_rust_sqlx_conflict_directive",
        &[("conflicts", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    // The directive comment suppresses `documented` (line 3) only.
    let lines: Vec<u64> = findings(&report["conflicts"]).iter().map(|f| f.1).collect();
    assert_eq!(lines, [8]);
}
