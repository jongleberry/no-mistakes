use super::support::Database;
use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;

#[test]
fn check_reads_live_catalog_into_the_migration_projection() {
    let Some(database) = Database::create("check_supplement") else {
        return;
    };
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/fixture");
    database.load(&root.join("live-db.sql"));
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join("saved.yml"))
        .args(["--connection-env", "TEST_CATALOG_CONNECTION", "--catalog-conflict-treatment", "both",
            "--format", "json", "--lock-timeout", "0"])
        .env("TEST_CATALOG_CONNECTION", database.url())
        .output()
        .unwrap();
    let report: Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&output.stderr)));
    let findings = report["rules"].as_array().unwrap();
    assert!(findings.iter().all(|rule| rule["file"] == "<postgres-schema>"), "{report}");
    assert!(findings.iter().any(|rule| rule["message"].as_str().unwrap().contains("[database]") &&
        rule["target"].as_str().unwrap().contains("dbName")), "{report}");
    assert!(findings.iter().any(|rule| rule["message"].as_str().unwrap().contains("[sql]") &&
        rule["target"].as_str().unwrap().contains("sqlName")), "{report}");
    assert!(report["warnings"].as_array().unwrap().iter().any(|warning| warning.as_str().unwrap().contains("01_accounts.sql:3")), "{report}");
}

#[test]
fn partial_live_catalog_keeps_catalog_independent_lock_findings() {
    let Some(database) = Database::create("check_partial_lock_evidence") else {
        return;
    };
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/fixture");
    database.load(&root.join("live-db.sql"));
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join("partial-lock-evidence.yml"))
        .args([
            "--connection-env",
            "TEST_CATALOG_CONNECTION",
            "--catalog-conflict-treatment",
            "database",
            "--format",
            "json",
            "--lock-timeout",
            "0",
        ])
        .env("TEST_CATALOG_CONNECTION", database.url())
        .output()
        .unwrap();
    let report: Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&output.stderr)));
    assert_eq!(output.status.code(), Some(1), "{report}");
    assert!(report["rules"].as_array().unwrap().iter().any(|finding| {
        finding["file"] == "partial-evidence.ts" && finding["target"] == "table-lock"
    }), "{report}");
    assert!(report["warnings"].as_array().unwrap().iter().any(|warning| {
        warning.as_str().unwrap().contains("row-security evidence is unavailable")
    }), "{report}");
}
