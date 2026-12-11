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
    assert_eq!(findings.len(), 2, "{report}");
    assert_eq!(findings[0]["file"], "01_accounts.sql");
    assert_eq!(findings[0]["line"], 3);
    assert_eq!(findings[0]["target"], "column:accounts.sqlName");
    assert_eq!(findings[1]["file"], "01_accounts.sql");
    assert_eq!(findings[1]["line"], 5);
    assert_eq!(findings[1]["target"], "column:account_archive.archiveName");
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

#[test]
fn live_catalog_matches_common_column_defaults_without_conflicts() {
    let Some(database) = Database::create("check_common_defaults") else {
        return;
    };
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/fixture");
    database.load(&root.join("common-defaults.sql"));
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join("common-defaults.yml"))
        .args([
            "--connection-env",
            "TEST_CATALOG_CONNECTION",
            "--catalog-conflicts",
            "error",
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
    assert_eq!(output.status.code(), Some(0), "{report}");
    assert_eq!(report["rules"], serde_json::json!([]), "{report}");
    assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
}

#[test]
fn scoped_write_only_view_evidence_check_json_snapshot() {
    use crate::check_json_snapshot::{assert_saved_fixture_report, rules_path};

    let replay = rules_path("postgres-table-shape", "fixture", "possibly-surviving-view");
    let saved = rules_path("postgres-table-shape", "fixture", "write-only-view-evidence");
    let report = assert_saved_fixture_report(
        "postgres_scoped_write_only_view_evidence",
        &[
            ("outside_rule_scope", replay.clone(), replay.join(".no-mistakes.yml")),
            ("survival_confirmed", replay.clone(), replay.join("catalog.yml")),
            ("stale_saved_catalog", saved.clone(), saved.join(".no-mistakes.yml")),
            ("matching_saved_catalog", saved.clone(), saved.join("matching.yml")),
            ("dropped_view_comment_check", replay.clone(), replay.join("comments.yml")),
        ],
        &[],
        &[],
    );
    assert_eq!(report["outside_rule_scope"]["exitCode"], 1);
    assert_eq!(report["survival_confirmed"]["exitCode"], 0);
    assert_eq!(report["survival_confirmed"]["report"]["rules"], serde_json::json!([]));
    assert_eq!(report["stale_saved_catalog"]["exitCode"], 1);
    let stale = report["stale_saved_catalog"]["report"]["rules"].as_array().unwrap();
    assert_eq!(stale.len(), 1);
    assert!(stale[0]["target"].is_null());
    assert_eq!(
        report["matching_saved_catalog"]["report"]["rules"][0]["target"],
        "column:events.payload"
    );
    assert_eq!(report["dropped_view_comment_check"]["exitCode"], 0);
    assert_eq!(
        report["dropped_view_comment_check"]["report"]["rules"],
        serde_json::json!([])
    );
}

#[test]
fn recovered_whole_row_reads_keep_the_verified_schema_check_json_snapshot() {
    use crate::check_json_snapshot::{assert_saved_fixture_report, rules_path};

    let root = rules_path("postgres-table-shape", "fixture", "recovered-whole-row");
    let report = assert_saved_fixture_report(
        "postgres_recovered_whole_row_schema",
        &[("unscoped_catalog", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let findings = report["unscoped_catalog"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{report}");
    assert_eq!(findings[0]["target"], "column:audit.accounts.payload");
}

#[test]
fn system_view_read_keeps_same_named_application_column_write_only() {
    use crate::check_json_snapshot::{assert_saved_fixture_report, rules_path};

    let root = rules_path("postgres-table-shape", "fixture", "system-view-write-only");
    let report = assert_saved_fixture_report(
        "postgres_system_view_write_only",
        &[("system_sources", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let report = &report["system_sources"];
    assert_eq!(report["exitCode"], 1);
    let findings = report["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["target"], "column:accounts.name");
}

#[test]
fn write_only_view_evidence_escapes_delimiters_in_human_output() {
    use crate::check_json_snapshot::rules_path;

    let root = rules_path("postgres-table-shape", "fixture", "possibly-surviving-view");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(root)
        .args(["--format", "human", "--lock-timeout", "0"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains(r"retained\u{23}#[literal]\u{3a}:name"), "{stdout}");
    assert!(!stdout.contains("##["), "{stdout}");
    assert!(!stdout.contains("::"), "{stdout}");
}

#[test]
fn live_catalog_restores_write_only_checks_for_an_unbound_view() {
    let Some(database) = Database::create("write_only_view_evidence") else {
        return;
    };
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-table-shape/fixture/write-only-view-evidence");
    database.load(&root.join("table.sql"));
    database.load(&root.join("views.sql"));
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join("live.yml"))
        .args([
            "--connection-env",
            "TEST_CATALOG_CONNECTION",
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
    let findings = report["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{report}");
    assert_eq!(findings[0]["target"], "column:events.payload", "{report}");
    assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
}

#[test]
fn system_view_recovery_requires_matching_reads_and_system_namespace_evidence() {
    use crate::check_json_snapshot::{assert_saved_fixture_report, rules_path};

    let root = rules_path("postgres-table-shape", "fixture", "system-view-recovery");
    let cases = [
        ("matching", ".no-mistakes.yml"),
        ("missing_inventory", "without-inventory.yml"),
        ("stale_routine", "stale.yml"),
    ]
    .map(|(case, config)| (case, root.clone(), root.join(config)));
    let report = assert_saved_fixture_report("postgres_system_view_recovery", &cases, &[], &[]);
    assert_eq!(report["matching"]["report"]["rules"][0]["target"], "column:accounts.name");
    for case in ["missing_inventory", "stale_routine"] {
        let finding = &report[case]["report"]["rules"][0];
        assert!(finding["target"].is_null(), "{report}");
        let message = finding["message"].as_str().unwrap();
        assert!(message.contains("could not prove this view definition"), "{report}");
        assert_eq!(
            message.contains("--search-path-schema pg_catalog"),
            case == "missing_inventory",
            "{report}"
        );
    }
}
