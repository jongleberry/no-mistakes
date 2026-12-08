use std::path::PathBuf;
use std::process::Command;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/fallbacks")
}

#[test]
fn postgres_supplement_warns_when_both_drops_database_checks() {
    let root = fixture();
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join("both-drop.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let rules = report["rules"].as_array().unwrap();
    assert!(
        rules.iter().any(|finding| {
            finding["rule"] == "postgres-column-naming"
                && finding["target"] == "column:deliveries.badCol"
        }),
        "{report}"
    );
    assert!(
        report["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| {
                warning.as_str().is_some_and(|text| {
                    text.starts_with(
                        "Skipped database-side postgres-column-naming for conflictTreatment: both:",
                    )
                })
            }),
        "{report}"
    );
}

#[test]
fn postgres_supplement_keeps_sql_only_lock_ordering_and_downgrades_partition_keys() {
    let root = fixture();
    let lock_output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join("lock-drift.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert_eq!(lock_output.status.code(), Some(1));
    let lock_report: serde_json::Value = serde_json::from_slice(&lock_output.stdout).unwrap();
    assert!(
        lock_report["rules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|finding| {
                finding["rule"] == "postgres-lock-ordering"
                    && finding["target"] == "lock-ordering"
                    && finding["file"] == "queries.ts"
            }),
        "{lock_report}"
    );
    assert!(
        lock_report["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| {
                warning
                    .as_str()
                    .is_some_and(|text| text.contains("keeping SQL-only lock ordering checks"))
            }),
        "{lock_report}"
    );

    let pred_output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join("predicates-downgrade.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert_eq!(pred_output.status.code(), Some(1));
    let pred_report: serde_json::Value = serde_json::from_slice(&pred_output.stdout).unwrap();
    assert!(
        pred_report["rules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|finding| {
                finding["rule"] == "postgres-required-predicates"
                    && finding["target"] == "deliveries"
                    && finding["import"] == "deliveries.tenant_id"
            }),
        "{pred_report}"
    );
    assert!(
        pred_report["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| {
                warning.as_str().is_some_and(|text| {
                    text.contains("postgres-required-predicates skipped partitionKeys checks")
                })
            }),
        "{pred_report}"
    );
}
