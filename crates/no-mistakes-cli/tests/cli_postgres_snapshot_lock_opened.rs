use super::check_json_snapshot;

#[test]
fn postgres_lock_opened_transaction_gaps_check_json_snapshot() {
    // `clean.ts` holds the reads and controls that must stay quiet.
    let root = check_json_snapshot::rules_path(
        "postgres-lock-inventory",
        "fixture",
        "opened-transaction-gaps",
    );
    let config = root.join(".no-mistakes.yml");
    // `postgres-lock-reason` reads the same gaps.
    let reason = root.join("lock-reason.yml");
    check_json_snapshot::assert_saved_fixture(
        "postgres_lock_opened_gaps",
        &[
            ("lock_inventory", root.clone(), config),
            ("lock_reason", root, reason),
        ],
    );
}

#[test]
fn postgres_named_callback_check_json_snapshot() {
    // Each locking or unreadable callback form sits beside its clean twin in
    // `src/callbacks.ts`; `onCommitQuiet` must stay silent.
    let root =
        check_json_snapshot::rules_path("postgres-lock-inventory", "fixture", "named-callback");
    check_json_snapshot::assert_saved_fixture(
        "postgres_named_callback",
        &[
            (
                "lock_inventory",
                root.clone(),
                root.join(".no-mistakes.yml"),
            ),
            ("lock_reason", root.clone(), root.join("lock-reason.yml")),
        ],
    );
}

#[test]
fn postgres_lock_written_rows_destructured_callback_check_json_snapshot() {
    let root = check_json_snapshot::rules_path(
        "postgres-lock-written-rows-only",
        "fixture",
        "destructured-callback",
    );
    let config = root.join(".no-mistakes.yml");
    let report = check_json_snapshot::assert_saved_fixture_report(
        "postgres_lock_written_rows_destructured_callback",
        &[("destructured_callback", root, config)],
        &[],
        &[],
    );
    let findings = report["destructured_callback"]["report"]["rules"]
        .as_array()
        .unwrap();
    let mut summary: Vec<_> = findings
        .iter()
        .map(|f| (f["line"].as_u64().unwrap(), f["target"].as_str().unwrap()))
        .collect();
    summary.sort_unstable();
    assert_eq!(
        summary,
        vec![
            (6, "table-lock"),
            (13, "constant-advisory-lock"),
            (20, "unanalyzable"),
            (27, "unanalyzable"),
        ]
    );
}
