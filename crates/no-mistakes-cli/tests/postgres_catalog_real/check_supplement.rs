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
        .args([
            "--connection-env",
            "TEST_CATALOG_CONNECTION",
            "--catalog-conflict-treatment",
            "both",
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
    let findings = report["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 2, "{report}");
    assert_eq!(findings[0]["file"], "01_accounts.sql");
    assert_eq!(findings[0]["line"], 3);
    assert_eq!(findings[0]["target"], "column:accounts.sqlName");
    assert_eq!(findings[1]["file"], "01_accounts.sql");
    assert_eq!(findings[1]["line"], 5);
    assert_eq!(findings[1]["target"], "column:account_archive.archiveName");
    assert!(
        report["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| warning.as_str().unwrap().contains("01_accounts.sql:3")),
        "{report}"
    );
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
    assert!(
        report["rules"].as_array().unwrap().iter().any(|finding| {
            finding["file"] == "partial-evidence.ts" && finding["target"] == "table-lock"
        }),
        "{report}"
    );
    assert!(
        report["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| {
                warning
                    .as_str()
                    .unwrap()
                    .contains("row-security evidence is unavailable")
            }),
        "{report}"
    );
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

include!("check_supplement/view_reads.rs");

#[test]
fn bootstrap_overload_blocks_early_text_reprints() {
    let Some(database) = Database::create("varchar_bootstrap") else {
        return;
    };
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/fixture");
    database.load(&root.join("operator-bootstrap.sql"));
    let catalog = database.catalog("public", None);
    let sales = &catalog["tables"]["sales"];
    assert_eq!(sales["implicitVarcharToIntegerCast"], false);
    assert_eq!(
        sales["varcharComparisonCompetitors"],
        serde_json::json!(["="])
    );
    let output = check_operator_stock(&database, &root);
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let conflicts = report["incomplete"].to_string();
    assert!(conflicts.contains("public.sales.early"), "{report}");
    assert!(conflicts.contains("public.sales.wide"), "{report}");
}

#[test]
fn stock_integer_operator_is_hidden_during_varchar_replay() {
    let Some(database) = Database::create("varchar_integer") else {
        return;
    };
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/fixture");
    database.load(&root.join("operator-functions.sql"));
    database.load(&root.join("01-integer.sql"));
    database.load(&root.join("02-exact.sql"));
    // The migration installed the pair, but pg_catalog's identical signature wins.
    let visible = database.query(
        "SET search_path = pg_catalog, public;
         SELECT pg_catalog.pg_operator_is_visible('public.=(integer,integer)'::regoperator)",
    );
    assert_eq!(visible.trim(), "f");
    let catalog = database.catalog("public", None);
    let sales = &catalog["tables"]["sales"];
    assert_eq!(sales["implicitVarcharToIntegerCast"], false);
    assert_eq!(sales["varcharComparisonCompetitors"], serde_json::json!([]));
    assert_eq!(sales["varcharOperators"]["="], "public");

    let output = check_operator_stock(&database, &root);
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(output.status.success(), "{report}");
    assert!(report.get("incomplete").is_none(), "{report}");
    insta::assert_snapshot!(
        "stock_integer_operator_check",
        serde_json::to_string_pretty(&report).unwrap()
    );
}

fn check_operator_stock(database: &Database, root: &std::path::Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(root)
        .arg("--config")
        .arg(root.join("operator-stock.yml"))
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
        .unwrap()
}

#[test]
fn live_materialized_view_allowances_respect_catalog_scope() {
    use crate::check_json_snapshot::{assert_saved_fixture_report, rules_path};

    let Some(database) = Database::create("live_view_allowances") else {
        return;
    };
    let root = rules_path(
        "unused-rule-exceptions",
        "fixture",
        "materialized-view-review",
    );
    database.load(&root.join("live-schema.sql"));
    let live = root.join("live");
    let result = assert_saved_fixture_report(
        "postgres_live_materialized_view_allowances",
        &[
            ("full", live.clone(), PathBuf::new()),
            ("scoped", live.clone(), live.join("scoped.yml")),
        ],
        &[("TEST_CATALOG_CONNECTION", database.url())],
        &["--connection-env", "TEST_CATALOG_CONNECTION"],
    );
    let full = result["full"]["report"]["rules"].as_array().unwrap();
    assert_eq!(full.len(), 2, "{result}");
    assert!(
        full.iter().any(|finding| {
            finding["rule"] == "unused-allow-entry"
                && finding["target"] == "materialized-view:quiet_totals"
        }),
        "{result}"
    );
    let scoped = result["scoped"]["report"]["rules"].as_array().unwrap();
    assert_eq!(scoped.len(), 1, "{result}");
    assert_eq!(
        scoped[0]["target"], "materialized-view:visible_totals",
        "{result}"
    );
}

include!("check_supplement/ordered_overloads.rs");
