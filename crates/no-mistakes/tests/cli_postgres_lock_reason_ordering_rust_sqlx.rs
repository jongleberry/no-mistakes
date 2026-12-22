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
    let reasons = assert_saved_fixture_report(
        "postgres_lock_reason_rust_sqlx",
        &[("reasons", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    // Dynamic SQL and a parse error are advisories by default, never silent.
    let advisories = reasons["reasons"]["report"]["advisories"]
        .as_array()
        .unwrap();
    let mut gaps: Vec<_> = advisories
        .iter()
        .map(|entry| {
            (
                entry["file"].as_str().unwrap(),
                entry["line"].as_u64().unwrap(),
            )
        })
        .collect();
    gaps.sort_unstable();
    assert_eq!(gaps, [("src/dynamic.rs", 2), ("src/invalid.rs", 1)]);
    // Reasoned sites (lines 2-7) and the read-only query stay quiet.
    assert_eq!(
        locations(&reasons["reasons"]),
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
            ("src/invalid.rs".into(), 1, "unanalyzable".into()),
        ]
    );
}

fn ordering_with_policy(mode: &str) -> serde_json::Value {
    let fixture = format!("rust-sqlx-{mode}");
    let root = rules_path("postgres-lock-ordering", "fixture", &fixture);
    assert_saved_fixture_report(
        &format!("postgres_lock_ordering_rust_sqlx_{mode}"),
        &[("ordering", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    )
}

#[test]
fn rust_sqlx_lock_ordering_unanalyzable_sql_ignore_drops_every_gap_snapshot() {
    let reports = ordering_with_policy("ignore");
    // The parse failure and the dynamic statement are dropped; the real
    // ordering finding stays.
    assert_eq!(
        locations(&reports["ordering"]),
        [("src/accounts.rs".into(), 2, "lock-ordering".into())]
    );
    assert!(reports["ordering"]["report"]["advisories"]
        .as_array()
        .is_none_or(Vec::is_empty));
}

#[test]
fn rust_sqlx_lock_ordering_unanalyzable_sql_advise_reports_gaps_as_advisories_snapshot() {
    let reports = ordering_with_policy("advise");
    assert_eq!(
        locations(&reports["ordering"]),
        [("src/accounts.rs".into(), 2, "lock-ordering".into())]
    );
    let advisories = reports["ordering"]["report"]["advisories"]
        .as_array()
        .unwrap();
    let mut files: Vec<_> = advisories
        .iter()
        .map(|a| a["file"].as_str().unwrap())
        .collect();
    files.sort_unstable();
    assert_eq!(files, ["src/dynamic.rs", "src/invalid.rs"]);
}
