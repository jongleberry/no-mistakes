use std::path::PathBuf;
use std::process::Command;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/fixture")
}

#[test]
fn postgres_supplement_check_json_snapshot() {
    let root = fixture();
    super::check_json_snapshot::assert_saved_fixture(
        "postgres_supplement",
        &[
            ("saved", root.clone(), root.join("saved.yml")),
            ("without_catalog", root.clone(), root.join("static.yml")),
            ("allowed", root.clone(), root.join("allowed.yml")),
            ("old_format", root.clone(), root.join("stale.yml")),
        ],
    );
}

#[test]
fn postgres_supplement_old_catalog_reports_the_regeneration_command() {
    let root = fixture();
    super::check_json_snapshot::assert_saved_fixture(
        "postgres_supplement_old_catalog",
        &[(
            "old_catalog",
            root.clone(),
            root.join("old-catalog-path.yml"),
        )],
    );
}

#[test]
fn postgres_supplement_check_conflict_treatments_snapshot() {
    let root = fixture();
    let error = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_conflict_error",
        &[("saved", root.clone(), root.join("error.yml"))],
        &[],
        &["--catalog-conflicts", "error"],
    );
    assert_eq!(error["saved"]["exitCode"], 1);
    assert_eq!(error["saved"]["report"]["rules"], serde_json::json!([]));
    let both = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_both_sources",
        &[("saved", root.clone(), root.join("saved.yml"))],
        &[],
        &["--catalog-conflict-treatment", "both"],
    );
    let findings = both["saved"]["report"]["rules"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|finding| finding["message"].as_str().unwrap().starts_with("[sql]")));
    assert!(findings.iter().any(|finding| finding["message"]
        .as_str()
        .unwrap()
        .starts_with("[database]")));
}

#[test]
fn postgres_supplement_connection_env_reports_missing_name() {
    let root = fixture();
    let key = "NO_MISTAKES_MISSING_TEST_CATALOG_URL";
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join("saved.yml"))
        .args(["--connection-env", key, "--lock-timeout", "0"])
        .env_remove(key)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("connection environment variable is missing"));
}
