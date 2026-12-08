use super::check_json_snapshot::rules_path;
use super::saved_fixture;
use serde_json::Value;
use std::path::Path;
use std::process::Command;

fn inventory(root: &Path, write: bool) -> std::process::Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
    command
        .args(["postgres", "lock-inventory", "--root"])
        .arg(root)
        .args(["--config", ".no-mistakes.yml", "--lock-timeout", "0"]);
    if write {
        command.arg("--write-baseline");
    }
    command.output().unwrap()
}

#[test]
fn inventory_baseline_writer_only_tightens_and_never_accepts_unanalyzed_sql() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-lock-inventory/lifecycle");
    let fixture = saved_fixture::materialize("postgres-lock-inventory", "lifecycle");
    let output = inventory(fixture.path(), true);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let initial: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(initial["baselineUpdated"], true);
    assert_eq!(initial["counts"]["for-update"], 2);
    assert_eq!(initial["counts"]["advisory-lock"], 2);
    assert_eq!(initial["counts"]["helper"], 1);
    assert!(inventory(fixture.path(), false).status.success());
    std::fs::remove_file(fixture.path().join("locks.sql")).unwrap();
    assert!(!inventory(fixture.path(), false).status.success());
    assert!(inventory(fixture.path(), true).status.success());
    let shrunk = std::fs::read(fixture.path().join("baseline.json")).unwrap();
    std::fs::copy(root.join("locks.sql"), fixture.path().join("locks.sql")).unwrap();
    let rejected = inventory(fixture.path(), true);
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("only go down"));
    assert_eq!(
        std::fs::read(fixture.path().join("baseline.json")).unwrap(),
        shrunk
    );
    for name in ["unknown", "routine"] {
        let opaque = saved_fixture::materialize_path(&rules_path(
            "postgres-lock-inventory",
            "fixture",
            name,
        ));
        let rejected = inventory(opaque.path(), true);
        assert!(!rejected.status.success());
        assert!(String::from_utf8_lossy(&rejected.stderr).contains("unanalyzed"));
        assert!(!opaque.path().join("baseline.json").exists());
    }
}

#[test]
fn lock_inventory_cli_matches_public_library() {
    let root = rules_path("postgres-lock-inventory", "fixture", "added");
    let output = inventory(&root, false);
    assert_eq!(output.status.code(), Some(1));
    let cli: Value = serde_json::from_slice(&output.stdout).unwrap();
    let library = no_mistakes::postgres_lock_inventory::run(
        &no_mistakes::postgres_lock_inventory::PostgresLockInventoryOptions {
            root,
            config: Some(".no-mistakes.yml".into()),
            write_baseline: false,
        },
    )
    .unwrap();
    assert_eq!(cli, serde_json::to_value(library).unwrap());
}

#[test]
fn inventory_baseline_unanalyzed_ratchets_both_sites_and_unresolved_inputs() {
    let variants = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-lock-inventory/baseline-unanalyzed-variants");
    let fixture = saved_fixture::materialize("postgres-lock-inventory", "baseline-unanalyzed");
    let root = fixture.path();

    let initial_read = inventory(root, false);
    assert_eq!(initial_read.status.code(), Some(1));
    let before: Value = serde_json::from_slice(&initial_read.stdout).unwrap();
    assert_eq!(before["baselineUnanalyzed"], true);
    assert_eq!(
        before["unanalyzedByReason"]["executor SQL could not be resolved"],
        3
    );
    assert_eq!(
        before["unanalyzedByReason"]["SQL could not be parsed completely"],
        1
    );
    assert_eq!(before["unanalyzedByDirectory"]["src/orders"], 2);
    assert_eq!(before["unanalyzedByDirectory"]["src/billing"], 1);
    assert_eq!(before["unanalyzedByDirectory"]["migrations"], 1);

    let written = inventory(root, true);
    assert!(
        written.status.success(),
        "{}",
        String::from_utf8_lossy(&written.stderr)
    );
    let wrote: Value = serde_json::from_slice(&written.stdout).unwrap();
    assert_eq!(wrote["baselineUpdated"], true);
    assert_eq!(wrote["added"], serde_json::json!([]));
    assert_eq!(wrote["unanalyzedAdded"], serde_json::json!([]));
    let baseline_v1: Value =
        serde_json::from_slice(&std::fs::read(root.join("baseline.json")).unwrap()).unwrap();
    assert_eq!(baseline_v1["version"], 1);
    assert_eq!(baseline_v1["sites"].as_array().unwrap().len(), 2);
    let unanalyzed_entries = baseline_v1["unanalyzed"].as_array().unwrap();
    assert_eq!(unanalyzed_entries.len(), 4);
    assert!(unanalyzed_entries
        .iter()
        .all(|entry| entry["key"].is_string() && entry.get("line").is_none()));

    let clean = inventory(root, false);
    assert!(clean.status.success());

    let orders = root.join("src/orders/repo.ts");
    let baseline_bytes = std::fs::read(root.join("baseline.json")).unwrap();
    for variant in [
        "orders-grew.ts",
        "orders-added-lock.ts",
        "orders-swapped-to-unresolved.ts",
    ] {
        std::fs::copy(variants.join(variant), &orders).unwrap();
        assert_eq!(inventory(root, false).status.code(), Some(1), "{variant}");
        let refused = inventory(root, true);
        assert!(!refused.status.success(), "{variant}");
        assert!(
            String::from_utf8_lossy(&refused.stderr).contains("only go down"),
            "{variant}"
        );
        assert_eq!(
            std::fs::read(root.join("baseline.json")).unwrap(),
            baseline_bytes,
            "{variant}"
        );
    }

    std::fs::copy(variants.join("orders-shrunk.ts"), &orders).unwrap();
    let shrunk_read = inventory(root, false);
    assert_eq!(shrunk_read.status.code(), Some(1));
    let shrunk_json: Value = serde_json::from_slice(&shrunk_read.stdout).unwrap();
    assert_eq!(
        shrunk_json["unanalyzedRemoved"].as_array().unwrap().len(),
        1
    );
    assert!(inventory(root, true).status.success());
    assert!(inventory(root, false).status.success());

    std::fs::copy(variants.join("orders-removed-lock.ts"), &orders).unwrap();
    let removed_read = inventory(root, false);
    assert_eq!(removed_read.status.code(), Some(1));
    let removed_json: Value = serde_json::from_slice(&removed_read.stdout).unwrap();
    assert_eq!(removed_json["removed"].as_array().unwrap().len(), 1);
    assert_eq!(removed_json["unanalyzedAdded"], serde_json::json!([]));
    assert!(inventory(root, true).status.success());
    assert!(inventory(root, false).status.success());

    std::fs::remove_file(root.join("migrations/broken.sql")).unwrap();
    assert_eq!(inventory(root, false).status.code(), Some(1));
    assert!(inventory(root, true).status.success());
    let pruned: Value =
        serde_json::from_slice(&std::fs::read(root.join("baseline.json")).unwrap()).unwrap();
    assert_eq!(pruned["sites"].as_array().unwrap().len(), 1);
    assert_eq!(pruned["unanalyzed"].as_array().unwrap().len(), 2);
    assert!(inventory(root, false).status.success());
}

#[test]
fn inventory_failed_scan_cannot_spend_legacy_query_allowance() {
    let fixture = saved_fixture::materialize_path(
        &rules_path("postgres-lock-inventory", "fixture", "baseline-unanalyzed").join("clean"),
    );
    let root = fixture.path();
    let orders = root.join("src/orders/repo.ts");
    let baseline_bytes = std::fs::read(root.join("baseline.json")).unwrap();
    let variants = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-lock-inventory/baseline-unanalyzed-variants");
    std::fs::copy(variants.join("orders-unscannable.ts"), &orders).unwrap();
    let unscanned = inventory(root, false);
    assert_eq!(unscanned.status.code(), Some(1));
    let unscanned: Value = serde_json::from_slice(&unscanned.stdout).unwrap();
    assert_eq!(unscanned["removed"], serde_json::json!([]));
    assert_eq!(
        unscanned["failedScans"][0]["reason"],
        "TypeScript source could not be analyzed"
    );
    let check = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(root)
        .args(["--config", ".no-mistakes.yml", "--format", "json"])
        .output()
        .unwrap();
    let findings: Value = serde_json::from_slice(&check.stdout).unwrap();
    assert!(
        findings["rules"].as_array().unwrap().iter().any(|finding| {
            finding["file"] == "src/orders/repo.ts"
                && finding["target"] == "unanalyzable"
                && finding["message"]
                    .as_str()
                    .unwrap()
                    .contains("Restore source analysis")
        }),
        "{findings}"
    );
    assert_eq!(unscanned["unanalyzedAdded"], serde_json::json!([]));
    let refused = inventory(root, true);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr)
        .contains("selected files could not be analyzed: src/orders/repo.ts"));
    assert_eq!(
        std::fs::read(root.join("baseline.json")).unwrap(),
        baseline_bytes
    );
}

#[test]
fn inventory_native_parse_failure_does_not_prune_reviewed_locks() {
    let fixture = saved_fixture::materialize("postgres-lock-inventory", "native-scan-retention");
    let root = fixture.path();
    let initial = inventory(root, false);
    assert_eq!(initial.status.code(), Some(1));
    let initial: Value = serde_json::from_slice(&initial.stdout).unwrap();
    assert_eq!(initial["added"], serde_json::json!([]));
    assert_eq!(initial["removed"], serde_json::json!([]));
    assert_eq!(initial["unanalyzedAdded"], serde_json::json!([]));
    assert_eq!(initial["unanalyzedRemoved"].as_array().unwrap().len(), 1);
    let original = std::fs::read(root.join("baseline.json")).unwrap();
    std::fs::copy(root.join("unparseable.sql"), root.join("locks.sql")).unwrap();
    let output = inventory(root, false);
    assert_eq!(output.status.code(), Some(1));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["removed"], serde_json::json!([]), "{report}");
    assert_eq!(report["unanalyzedAdded"], serde_json::json!([]), "{report}");
    assert_eq!(report["failedScans"][0]["file"], "locks.sql", "{report}");
    let write = inventory(root, true);
    assert!(!write.status.success());
    assert!(String::from_utf8_lossy(&write.stderr)
        .contains("selected files could not be analyzed: locks.sql"));
    assert_eq!(std::fs::read(root.join("baseline.json")).unwrap(), original);
}

#[test]
fn inventory_embedded_parse_failure_reports_the_parser_line_and_retains_locks() {
    let fixture = saved_fixture::materialize_path(
        &rules_path("postgres-lock-inventory", "fixture", "baseline-unanalyzed").join("clean"),
    );
    let root = fixture.path();
    let variants = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-lock-inventory/baseline-unanalyzed-variants");
    std::fs::copy(
        variants.join("orders-invalid-sql.ts"),
        root.join("src/orders/repo.ts"),
    )
    .unwrap();
    assert_parse_failure_preserves_baseline(root, "src/orders/repo.ts", 5);
}

#[test]
fn inventory_embedded_parse_diagnostic_survives_suppressed_opening() {
    let fixture = saved_fixture::materialize_path(
        &rules_path("postgres-lock-inventory", "fixture", "baseline-unanalyzed").join("clean"),
    );
    let root = fixture.path();
    let variants = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-lock-inventory/baseline-unanalyzed-variants");
    std::fs::copy(
        variants.join("orders-multiline-invalid-sql.ts"),
        root.join("src/orders/repo.ts"),
    )
    .unwrap();
    assert_parse_failure_preserves_baseline(root, "src/orders/repo.ts", 7);
    let check = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(root)
        .args(["--config", ".no-mistakes.yml", "--format", "json"])
        .output()
        .unwrap();
    let report: Value = serde_json::from_slice(&check.stdout).unwrap();
    assert!(
        report["rules"].as_array().unwrap().iter().any(|finding| {
            finding["rule"] == "postgres-lock-inventory" && finding["line"] == 7
        }),
        "{report}"
    );
}

#[test]
fn inventory_truncated_executor_alternatives_retain_observed_parse_failure() {
    let fixture = saved_fixture::materialize_path(
        &rules_path("postgres-lock-inventory", "fixture", "baseline-unanalyzed").join("clean"),
    );
    let root = fixture.path();
    let variants = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-lock-inventory/baseline-unanalyzed-variants");
    std::fs::copy(
        variants.join("orders-truncated-invalid-sql.ts"),
        root.join("src/orders/repo.ts"),
    )
    .unwrap();
    assert_parse_failure_preserves_baseline(root, "src/orders/repo.ts", 5);
}

#[test]
fn inventory_native_parse_diagnostic_survives_suppression_of_earlier_routine() {
    let fixture = saved_fixture::materialize("postgres-lock-inventory", "native-scan-retention");
    let root = fixture.path();
    std::fs::copy(
        root.join("routine-before-parse-error.sql"),
        root.join("locks.sql"),
    )
    .unwrap();
    assert_parse_failure_preserves_baseline(root, "locks.sql", 6);
    let check = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(root)
        .args(["--config", ".no-mistakes.yml", "--format", "json"])
        .output()
        .unwrap();
    let report: Value = serde_json::from_slice(&check.stdout).unwrap();
    let findings: Vec<_> = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding["rule"] == "postgres-lock-inventory")
        .collect();
    assert_eq!(findings.len(), 1, "{report}");
    assert_eq!(findings[0]["line"], 6, "{report}");
}

#[test]
fn inventory_wholly_unparseable_native_file_cannot_spend_legacy_allowance() {
    let fixture = saved_fixture::materialize("postgres-lock-inventory", "native-scan-retention");
    let root = fixture.path();
    std::fs::copy(root.join("unparseable-only.sql"), root.join("locks.sql")).unwrap();
    std::fs::copy(
        root.join("legacy-debt-only.json"),
        root.join("baseline.json"),
    )
    .unwrap();
    assert_parse_failure_preserves_baseline(root, "locks.sql", 1);
}

#[test]
fn inventory_wholly_unparseable_native_file_cannot_create_baseline() {
    for case in ["failed-native-init", "failed-native-with-utility"] {
        let fixture = saved_fixture::materialize_path(
            &rules_path("postgres-lock-inventory", "fixture", "baseline-unanalyzed").join(case),
        );
        let root = fixture.path();
        let refused = inventory(root, true);
        assert!(!refused.status.success(), "{case}");
        assert!(String::from_utf8_lossy(&refused.stderr).contains("locks.sql"));
        assert!(!root.join("baseline.json").exists(), "{case}");
    }
}

fn assert_parse_failure_preserves_baseline(root: &Path, file: &str, line: usize) {
    let original = std::fs::read(root.join("baseline.json")).unwrap();
    let output = inventory(root, false);
    assert_eq!(output.status.code(), Some(1));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["removed"], serde_json::json!([]), "{report}");
    assert_eq!(report["unanalyzedAdded"], serde_json::json!([]), "{report}");
    assert_eq!(
        report["failedScans"],
        serde_json::json!([{"file": file, "line": line, "reason": "SQL could not be parsed completely"}]),
        "{report}"
    );
    let write = inventory(root, true);
    assert!(!write.status.success());
    assert!(String::from_utf8_lossy(&write.stderr).contains(file));
    assert_eq!(std::fs::read(root.join("baseline.json")).unwrap(), original);
}

#[test]
fn inventory_multiline_native_parse_failure_uses_error_line() {
    let fixture = saved_fixture::materialize("postgres-lock-inventory", "native-scan-retention");
    let root = fixture.path();
    std::fs::copy(
        root.join("multiline-parse-error.sql"),
        root.join("locks.sql"),
    )
    .unwrap();
    assert_parse_failure_preserves_baseline(root, "locks.sql", 3);
    let check = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(root)
        .args(["--config", ".no-mistakes.yml", "--format", "json"])
        .output()
        .unwrap();
    let report: Value = serde_json::from_slice(&check.stdout).unwrap();
    assert!(
        report["rules"].as_array().unwrap().iter().any(|finding| {
            finding["rule"] == "postgres-lock-inventory" && finding["line"] == 3
        }),
        "{report}"
    );
}

#[test]
fn inventory_truncated_executor_spends_only_one_legacy_allowance() {
    let fixture = saved_fixture::materialize_path(
        &rules_path("postgres-lock-inventory", "fixture", "baseline-unanalyzed").join("clean"),
    );
    let root = fixture.path();
    std::fs::remove_file(root.join("migrations/broken.sql")).unwrap();
    let variants = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-lock-inventory/baseline-unanalyzed-variants");
    std::fs::copy(
        variants.join("orders-truncated-invalid-sql.ts"),
        root.join("src/orders/repo.ts"),
    )
    .unwrap();
    std::fs::copy(
        variants.join("legacy-truncated-debt.json"),
        root.join("baseline.json"),
    )
    .unwrap();
    let observed = inventory(root, false);
    assert!(
        observed.status.success(),
        "{} {}",
        String::from_utf8_lossy(&observed.stdout),
        String::from_utf8_lossy(&observed.stderr)
    );
    let report: Value = serde_json::from_slice(&observed.stdout).unwrap();
    assert_eq!(
        report["unanalyzed"].as_array().unwrap().len(),
        1,
        "{report}"
    );
    assert_eq!(report["unanalyzedAdded"], serde_json::json!([]), "{report}");
    let updated = inventory(root, true);
    assert!(
        updated.status.success(),
        "{}",
        String::from_utf8_lossy(&updated.stderr)
    );
}

#[test]
fn inventory_fingerprint_unanalyzed_survives_line_moves_and_reports_stale_allowances() {
    let variants = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-lock-inventory/fingerprint-lifecycle-variants");
    let fixture = saved_fixture::materialize("postgres-lock-inventory", "fingerprint-lifecycle");
    let root = fixture.path();
    let repo = root.join("src/repo.ts");

    // Start from a legacy per-file baseline and convert it to fingerprint-keyed on write.
    std::fs::copy(
        variants.join("legacy-per-file.json"),
        root.join("baseline.json"),
    )
    .unwrap();
    assert!(inventory(root, false).status.success());
    assert!(inventory(root, true).status.success());
    let keyed: Value =
        serde_json::from_slice(&std::fs::read(root.join("baseline.json")).unwrap()).unwrap();
    let entries = keyed["unanalyzed"].as_array().unwrap();
    assert_eq!(entries.len(), 2);
    assert!(entries
        .iter()
        .all(|entry| entry["key"].is_string() && entry.get("line").is_none()));

    // 1. Adding a blank line above both calls passes with no baseline change.
    std::fs::copy(variants.join("moved.ts"), &repo).unwrap();
    assert!(inventory(root, false).status.success());

    // 2. Making one call analyzable reports a stale allowance until tightened.
    std::fs::copy(variants.join("shrunk.ts"), &repo).unwrap();
    let stale = inventory(root, false);
    assert_eq!(stale.status.code(), Some(1));
    let stale_json: Value = serde_json::from_slice(&stale.stdout).unwrap();
    assert_eq!(stale_json["unanalyzedRemoved"].as_array().unwrap().len(), 1);

    // 3. Making one call analyzable and adding a new unresolved call fails and refuses write.
    std::fs::copy(variants.join("swapped.ts"), &repo).unwrap();
    let swapped = inventory(root, false);
    assert_eq!(swapped.status.code(), Some(1));
    let swapped_json: Value = serde_json::from_slice(&swapped.stdout).unwrap();
    assert_eq!(swapped_json["unanalyzedAdded"].as_array().unwrap().len(), 1);
    assert!(!inventory(root, true).status.success());

    // Tightening after resolving one call succeeds and becomes clean.
    std::fs::copy(variants.join("shrunk.ts"), &repo).unwrap();
    assert!(inventory(root, true).status.success());
    assert!(inventory(root, false).status.success());
}
