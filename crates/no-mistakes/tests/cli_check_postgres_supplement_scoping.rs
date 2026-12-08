use super::check_json_snapshot::assert_saved_fixture;
use std::path::PathBuf;
use std::process::Command;

fn coverage_scoping_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/coverage-scoping")
}

#[test]
fn postgres_supplement_preserves_multischema_tables_when_catalog_schema_is_narrower() {
    let root = coverage_scoping_root();
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .args(["--config", "coverage-scoping.yml", "--format", "json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let rules = report["rules"].as_array().unwrap();
    assert!(
        rules.iter().any(|finding| {
            finding["rule"] == "postgres-table-shape"
                && finding["target"]
                    .as_str()
                    .is_some_and(|t| t.contains("items"))
        }),
        "{report}"
    );
}

#[test]
fn postgres_supplement_lagging_catalog_database_treatment_keeps_catalogued_findings() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/fixture");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .args([
            "--config",
            "lagging-catalog-opaque.yml",
            "--catalog-conflict-treatment",
            "database",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let rules = report["rules"].as_array().unwrap();
    assert!(
        rules.iter().any(|finding| {
            finding["rule"] == "postgres-table-shape" && finding["target"] == "table:accounts"
        }),
        "{report}"
    );
}

#[test]
fn postgres_supplement_cross_schema_partition_leaf_issue_6213() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/issue-6213/fixture");
    assert_saved_fixture(
        "postgres_catalog_supplement_issue_6213",
        &[("issue-6213", root, PathBuf::new())],
    );
}
