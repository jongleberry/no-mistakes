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
    let unmatched = &reports["unmatched_scope"]["report"];
    assert!(unmatched["rules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|finding| {
            finding["rule"] == "postgres-column-naming" && finding["file"] == "catalog.json"
        }));
    assert!(unmatched["warnings"][0]
        .as_str()
        .unwrap()
        .contains("matched no migration files"));
}

#[test]
fn postgres_supplement_old_catalog_reports_the_regeneration_command() {
    let root = fixture();
    super::check_json_snapshot::assert_saved_fixture(
        "postgres_supplement_old_catalog",
        &[
            (
                "old_catalog",
                root.clone(),
                root.join("old-catalog-path.yml"),
            ),
            (
                "catalog_only",
                root.clone(),
                root.join("old-catalog-only.yml"),
            ),
        ],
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
    assert_eq!(findings.len(), 2);
    assert_eq!(findings[0]["file"], "01_accounts.sql");
    assert_eq!(findings[1]["rule"], "postgres-no-offset");
    assert!(result["report"]["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|warning| { !warning.as_str().unwrap().contains("missing-catalog.json") }));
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
    assert_eq!(skip["saved"]["exitCode"], 1);
    assert_eq!(
        skip["saved"]["report"]["rules"],
        error["saved"]["report"]["rules"]
    );
    let both = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_both_sources",
        &[("saved", root.clone(), root.join("saved.yml"))],
        &[],
        &["--catalog-conflict-treatment", "both"],
    );
    let findings = both["saved"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 2);
    assert_eq!(findings[0]["file"], "01_accounts.sql");
    assert_eq!(findings[0]["target"], "column:accounts.sqlName");
    assert_eq!(findings[1]["file"], "01_accounts.sql");
    assert_eq!(findings[1]["line"], 5);
    assert_eq!(findings[1]["target"], "column:account_archive.archiveName");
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
fn postgres_supplement_checks_constraints_without_a_catalog() {
    let root = fixture();
    let config = root.join("check-constraints-no-catalog.yml");
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_catalog_free_column_check",
        &[("catalog_free", root, config)],
        &[],
        &[],
    );
    assert_eq!(reports["catalog_free"]["exitCode"], 1);
    assert_eq!(
        reports["catalog_free"]["report"]["rules"][0]["target"],
        "column:public.metrics.request_count"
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
                "saved_lifecycle",
                root.clone(),
                root.join("lifecycle-saved.yml"),
            ),
            (
                "stale_lifecycle",
                root.clone(),
                root.join("lifecycle-stale.yml"),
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
        "table:public.deliveries"
    );
    assert_eq!(
        reports["lifecycle"]["report"]["rules"][0]["file"],
        "lifecycle.sql"
    );
    assert_eq!(
        reports["saved_lifecycle"]["report"]["rules"][0]["file"],
        "lifecycle.sql"
    );
    let stale = &reports["stale_lifecycle"];
    assert_eq!(stale["exitCode"], 1);
    let findings = stale["report"]["rules"].as_array().unwrap();
    assert!(findings.iter().any(|finding| {
        finding["rule"] == "postgres-status-with-lifecycle-timestamps"
            && finding["target"] == "table:deliveries"
    }));
    assert!(findings.iter().any(|finding| {
        finding["rule"] == "postgres-key-column-types"
            && finding["target"] == "constraint:job_keys.job_keys_pkey"
            && finding["file"] == "lifecycle-stale.sql"
    }));
    assert_eq!(reports["unknown_table"]["exitCode"], 0);
    assert!(reports["unknown_table"]["report"]["warnings"][0]
        .as_str()
        .unwrap()
        .contains("postgres-column-naming skipped checks"));
}

#[test]
fn postgres_supplement_database_view_conflict_check_json_snapshot() {
    let root = fixture();
    let cases = [("view", root.clone(), root.join("materialized-conflict.yml"))];
    for (treatment, name) in [
        ("database", "postgres_supplement_materialized_database"),
        ("both", "postgres_supplement_materialized_both"),
    ] {
        let reports = super::check_json_snapshot::assert_saved_fixture_report(
            name,
            &cases,
            &[],
            &["--catalog-conflict-treatment", treatment],
        );
        let result = &reports["view"];
        assert_eq!(result["exitCode"], 1);
        assert!(
            result["report"]["rules"]
                .as_array()
                .unwrap()
                .iter()
                .any(|finding| {
                    finding["rule"] == "postgres-materialized-view-shape"
                        && finding["message"]
                            .as_str()
                            .unwrap()
                            .contains("missing a usable, nonpartial unique index")
                }),
            "{result}"
        );
    }
}

#[test]
fn postgres_supplement_keeps_findings_when_other_facts_are_unavailable() {
    let root = fixture();
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_partial_evidence",
        &[
            (
                "mixed_shapes",
                root.clone(),
                root.join("incomplete-columns.yml"),
            ),
            (
                "ordering",
                root.clone(),
                root.join("ordering-with-migrations.yml"),
            ),
            ("index_drift", root.clone(), root.join("index-drift.yml")),
            (
                "skip_index_drift",
                root.clone(),
                root.join("skip-index-drift.yml"),
            ),
        ],
        &[],
        &[],
    );
    let mixed = reports["mixed_shapes"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert!(mixed
        .iter()
        .any(|finding| finding["target"] == "column:accounts.sqlName"));
    assert!(mixed
        .iter()
        .any(|finding| finding["rule"] == "postgres-sql-shape-policy"));
    let indexes = reports["index_drift"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert!(indexes
        .iter()
        .any(|finding| finding["target"] == "public.inventory.inventory_present_idx"));
    let ordering = reports["ordering"]["report"]["advisories"]
        .as_array()
        .unwrap();
    assert!(ordering
        .iter()
        .any(|finding| finding["rule"] == "postgres-lock-written-rows-only"));
}

#[test]
fn postgres_supplement_index_predicate_literal_casts_are_not_conflicts() {
    let root = fixture();
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_index_predicate_literal_casts",
        &[
            (
                "literal_cast",
                root.clone(),
                root.join("predicate-cast.yml"),
            ),
            (
                "control",
                root.clone(),
                root.join("predicate-cast-control.yml"),
            ),
        ],
        &[],
        &[],
    );
    let report = &reports["literal_cast"]["report"];
    assert_eq!(report["warnings"].as_array().unwrap().len(), 0);
    assert_eq!(report["rules"].as_array().unwrap().len(), 0);
    let control = &reports["control"]["report"];
    assert!(control["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|warning| warning
            .as_str()
            .unwrap()
            .contains("catalog conflict index:public.invoices.open_invoices_idx")));
}

#[test]
fn postgres_supplement_catalog_free_rewrites_warn() {
    let root = fixture();
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_catalog_free_rewrites",
        &[("offline", root.clone(), root.join("live-options.yml"))],
        &[],
        &[],
    );
    let warnings = reports["offline"]["report"]["warnings"].as_array().unwrap();
    assert!(warnings
        .iter()
        .any(|warning| warning.as_str().unwrap().contains("row-security evidence")));
    assert!(warnings.iter().any(|warning| warning
        .as_str()
        .unwrap()
        .contains("Skipped postgres-json-relation-ids")));
}

#[test]
fn postgres_supplement_untargeted_opaque_keeps_complete_catalog_rules() {
    let root = fixture();
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_untargeted_opaque",
        &[("opaque", root.clone(), root.join("untargeted-opaque.yml"))],
        &[],
        &[],
    );
    let opaque = &reports["opaque"];
    assert_eq!(opaque["exitCode"], 1);
    let rules = opaque["report"]["rules"].as_array().unwrap();
    assert!(rules.iter().any(|finding| {
        finding["rule"] == "postgres-table-shape" && finding["target"] == "table:items"
    }));
}

#[test]
fn postgres_supplement_requires_schema_catalog_path_without_migration_scope() {
    let root = fixture();
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join("missing-schema-catalog.yml"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("schemaCatalogPath") && !stderr.contains("unknown field"),
        "{stderr}"
    );
}

#[test]
fn postgres_supplement_skip_scopes_to_conflicting_objects() {
    let root = fixture();
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_skip_scoped",
        &[("skip_scoped", root.clone(), root.join("skip-scoped.yml"))],
        &[],
        &["--catalog-conflict-treatment", "skip"],
    );
    let result = &reports["skip_scoped"];
    assert_eq!(result["exitCode"], 1);
    let rules = result["report"]["rules"].as_array().unwrap();
    assert!(rules.iter().any(|finding| {
        finding["rule"] == "postgres-table-shape" && finding["target"] == "table:orders"
    }));
    assert!(rules.iter().any(|finding| {
        finding["rule"] == "postgres-column-check-constraints"
            && finding["target"] == "column:orders.bad_count"
    }));
    assert!(
        !rules.iter().any(|finding| finding["target"]
            .as_str()
            .unwrap_or("")
            .contains("accounts")),
        "{rules:?}"
    );
    let warnings = result["report"]["warnings"].as_array().unwrap();
    assert!(warnings.iter().any(|warning| {
        warning
            .as_str()
            .unwrap_or("")
            .contains("column:public.accounts.id")
    }));
}

#[test]
fn postgres_supplement_lagging_catalog_preserves_catalogued_findings() {
    let root = fixture();
    let cases = [
        ("baseline", root.clone(), root.join("lagging-baseline.yml")),
        (
            "lagging_sql",
            root.clone(),
            root.join("lagging-catalog.yml"),
        ),
        (
            "lagging_opaque",
            root.clone(),
            root.join("lagging-catalog-opaque.yml"),
        ),
    ];
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_lagging_catalog",
        &cases,
        &[],
        &[],
    );
    for name in ["baseline", "lagging_sql", "lagging_opaque"] {
        let report = &reports[name];
        assert_eq!(report["exitCode"], 1, "{name}: {report}");
        let rules = report["report"]["rules"].as_array().unwrap();
        assert!(
            rules.iter().any(|finding| {
                finding["rule"] == "postgres-table-shape" && finding["target"] == "table:accounts"
            }),
            "{name}: {rules:?}"
        );
        assert!(
            rules.iter().any(|finding| {
                finding["rule"] == "postgres-required-comments"
                    && finding["target"] == "table:accounts"
            }),
            "{name}: {rules:?}"
        );
    }

    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join("lagging-catalog.yml"))
        .args(["--catalog-conflict-treatment", "skip", "--format", "json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let skip_report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let rules = skip_report["rules"].as_array().unwrap();
    assert!(rules.iter().any(|f| f["rule"] == "postgres-table-shape"));
    assert!(rules
        .iter()
        .any(|f| f["rule"] == "postgres-required-comments"));
}

#[test]
fn postgres_supplement_default_only_drift_keeps_migration_evidence() {
    let root = fixture();
    let config = root.join("default-only-drift.yml");
    for treatment in [None, Some("database"), Some("skip")] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
        cmd.args(["check", "--root"])
            .arg(&root)
            .arg("--config")
            .arg(&config);
        if let Some(treatment) = treatment {
            cmd.args(["--catalog-conflict-treatment", treatment]);
        }
        let output = cmd.args(["--format", "json"]).output().unwrap();
        assert_eq!(output.status.code(), Some(0));
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let rules = report["rules"].as_array().unwrap();
        assert!(rules.is_empty(), "{report}");
        assert!(
            report["warnings"].as_array().unwrap().iter().any(|w| {
                let msg = w.as_str().unwrap_or("");
                msg.contains("table:public.events") && msg.contains("defaultOnly")
            }),
            "{report}"
        );
    }
}
