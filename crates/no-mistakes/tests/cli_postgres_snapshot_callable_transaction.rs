use super::check_json_snapshot::rules_path;
use super::cli_postgres_snapshot_lock_written_rows::snapshot;
use std::process::Command;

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

/// `baseline.jsonl` was written by a release that could not follow a callable
/// transaction. Its entry has nothing to do with that, so it must still match.
#[test]
fn postgres_lock_written_rows_saved_baseline_still_matches() {
    let root = rules_path(
        "postgres-lock-written-rows-only",
        "fixture",
        "saved-baseline",
    );
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--lock-timeout", "0", "check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join("checks.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let ratchet = &report["baselineRatchet"];
    assert_eq!(ratchet["counts"]["unanalyzable"]["baselined"], 1);
    assert_eq!(ratchet["new"], serde_json::json!([]));
    assert_eq!(ratchet["stale"], serde_json::json!([]));
}
