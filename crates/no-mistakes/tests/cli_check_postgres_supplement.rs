use std::path::PathBuf;
use std::process::Command;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/fixture")
}

#[test]
fn postgres_supplement_check_json_snapshot() {
    let root = fixture();
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement",
        &[
            ("saved", root.clone(), root.join("saved.yml")),
            ("without_catalog", root.clone(), root.join("static.yml")),
            (
                "offline_allowances",
                root.clone(),
                root.join("offline-allowances.yml"),
            ),
            (
                "sql_shapes_offline",
                root.clone(),
                root.join("sql-shapes-offline.yml"),
            ),
            ("allowed", root.clone(), root.join("allowed.yml")),
            ("old_format", root.clone(), root.join("stale.yml")),
            (
                "unmatched_scope",
                root.clone(),
                root.join("unmatched-migrations.yml"),
            ),
        ],
        &[],
        &[],
    );
    let saved = &reports["saved"];
    let findings = saved["report"]["rules"].as_array().unwrap();
    assert!(findings.iter().any(|finding| {
        finding["rule"] == "postgres-column-naming"
            && finding["target"] == "column:accounts.sqlName"
    }));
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
fn postgres_supplement_skips_an_excluded_missing_catalog() {
    let root = fixture();
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_excluded_catalog",
        &[(
            "excluded_catalog",
            root.clone(),
            root.join("excluded-catalog.yml"),
        )],
        &[],
        &[],
    );
    let result = &reports["excluded_catalog"];
    assert_eq!(result["exitCode"], 1);
    let findings = result["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["rule"], "postgres-no-offset");
    assert_eq!(result["report"]["warnings"], serde_json::json!([]));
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
    assert_eq!(
        error["saved"]["report"]["rules"][0]["target"],
        "column:accounts.sqlName"
    );
    let skip = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_explicit_skip",
        &[("saved", root.clone(), root.join("error.yml"))],
        &[],
        &["--catalog-conflict-treatment", "skip"],
    );
    assert_eq!(skip["saved"]["exitCode"], 0);
    assert_eq!(skip["saved"]["report"]["rules"], serde_json::json!([]));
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

#[test]
fn postgres_supplement_keeps_catalog_free_column_check_inactive() {
    let root = fixture();
    let config = root.join("check-constraints-no-catalog.yml");
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_catalog_free_column_check",
        &[("catalog_free", root, config)],
        &[],
        &[],
    );
    assert_eq!(reports["catalog_free"]["exitCode"], 0);
    assert_eq!(
        reports["catalog_free"]["report"]["rules"],
        serde_json::json!([])
    );
    assert_eq!(
        reports["catalog_free"]["report"]["warnings"],
        serde_json::json!([])
    );
}

#[test]
fn postgres_supplement_static_rules_respect_category_specific_evidence() {
    let root = fixture();
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_static_evidence",
        &[
            (
                "lifecycle",
                root.clone(),
                root.join("lifecycle-with-rls.yml"),
            ),
            (
                "unknown_table",
                root.clone(),
                root.join("unknown-table.yml"),
            ),
        ],
        &[],
        &[],
    );
    assert_eq!(reports["lifecycle"]["exitCode"], 1);
    assert_eq!(
        reports["lifecycle"]["report"]["rules"][0]["target"],
        "table:deliveries"
    );
    assert_eq!(reports["unknown_table"]["exitCode"], 0);
    assert!(reports["unknown_table"]["report"]["warnings"][0]
        .as_str()
        .unwrap()
        .contains("Skipped postgres-column-naming"));
}
