use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

fn locations(report: &serde_json::Value) -> Vec<(String, u64, String)> {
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
fn rust_sqlx_lock_reason_check_snapshot() {
    let root = rules_path("postgres-lock-reason", "fixture", "rust-sqlx");
    let reports = assert_saved_fixture_report(
        "postgres_lock_reason_rust_sqlx",
        &[("reasons", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    // Reasoned sites (lines 2-7) and the read-only query stay quiet.
    assert_eq!(
        locations(&reports["reasons"]),
        [
            ("src/ledger.rs".into(), 12, "for-update".into()),
            ("src/ledger.rs".into(), 15, "helper".into()),
        ]
    );
}

#[test]
fn rust_sqlx_lock_ordering_check_snapshot() {
    let root = rules_path("postgres-lock-ordering", "fixture", "rust-sqlx");
    let reports = assert_saved_fixture_report(
        "postgres_lock_ordering_rust_sqlx",
        &[("ordering", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    // ORDER BY, a block-comment directive and a single-row lock stay quiet.
    assert_eq!(
        locations(&reports["ordering"]),
        [
            ("src/accounts.rs".into(), 2, "lock-ordering".into()),
            ("src/dynamic.rs".into(), 2, "unanalyzable".into()),
        ]
    );
}
