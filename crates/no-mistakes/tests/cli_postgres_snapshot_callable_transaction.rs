use super::cli_postgres_snapshot_lock_written_rows::snapshot;

#[test]
fn postgres_lock_written_rows_callable_transaction_check_json_snapshot() {
    let reports = snapshot(
        "postgres_lock_written_rows_callable_transaction",
        &[("callable", "callable-transaction", "checks-fail.yml")],
    );
    let findings = reports["callable"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            (
                finding["file"].as_str().unwrap(),
                finding["line"].as_u64().unwrap(),
                finding["target"].as_str().unwrap(),
            )
        })
        .collect::<Vec<_>>();
    // Every line is named, so a helper that is silently not followed fails here
    // and nothing in clean.ts may be reported.
    assert_eq!(
        findings,
        [
            ("src/reported.ts", 11, "unanalyzable"),
            ("src/reported.ts", 20, "row-lock-unwritten-relation"),
            ("src/reported.ts", 25, "row-lock-unwritten-relation"),
            ("src/reported.ts", 31, "row-lock-unwritten-relation"),
            ("src/reported.ts", 36, "unanalyzable"),
            ("src/reported.ts", 41, "unanalyzable"),
            ("src/reported.ts", 47, "unanalyzable"),
        ]
    );
}
