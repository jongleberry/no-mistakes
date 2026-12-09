use std::path::PathBuf;
use std::process::Command;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/fallbacks")
}

#[test]
fn postgres_supplement_both_reports_drift_with_migration_findings() {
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
                    text.contains("both-drop.sql:2") && text.contains("primaryKey")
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

#[test]
fn postgres_group_a_preserves_named_objects_and_defers_incomplete_absence_claims() {
    let root = super::check_json_snapshot::rules_path(
        "postgres-table-shape",
        "fixture",
        "migration-review-evidence",
    );
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_group_a_review_evidence",
        &[
            ("static", root.clone(), root.join("static.yml")),
            ("supplement", root.clone(), root.join("supplement.yml")),
        ],
        &[],
        &[],
    );
    for mode in ["static", "supplement"] {
        let rules = reports[mode]["report"]["rules"].as_array().unwrap();
        let mut naming: Vec<_> = rules
            .iter()
            .filter(|f| f["rule"] == "postgres-object-naming")
            .map(|f| (f["target"].as_str().unwrap(), f["line"].as_u64().unwrap()))
            .collect();
        naming.sort_unstable_by_key(|(_, line)| *line);
        assert_eq!(
            naming,
            [
                ("index:archived_orders.archive_key", 3),
                ("view:legacy_view", 5),
                ("index:named_indexes.badname", 13)
            ]
        );
        assert!(
            rules
                .iter()
                .any(|f| f["target"] == "column:local_items.owner_id"),
            "{rules:?}"
        );
        let shape_targets: Vec<_> = rules
            .iter()
            .filter(|f| f["rule"] == "postgres-table-shape")
            .map(|f| f["target"].as_str().unwrap())
            .collect();
        if mode == "supplement" {
            assert_eq!(shape_targets, ["table:range_events"]);
        } else {
            assert!(shape_targets.is_empty(), "{rules:?}");
        }
        assert!(
            !rules.iter().any(|f| f["rule"] == "postgres-catalog-counts"),
            "{rules:?}"
        );
        assert_eq!(
            rules
                .iter()
                .filter(|f| f["rule"] == "postgres-array-columns")
                .count(),
            usize::from(mode == "static")
        );
    }
}

#[test]
fn postgres_group_a_checks_known_keys_with_partial_index_or_column_evidence() {
    let root = super::check_json_snapshot::rules_path(
        "postgres-key-column-types",
        "fixture",
        "migration-index-coverage",
    );
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_group_a_key_evidence",
        &[
            ("foreign", root.clone(), root.join("foreign.yml")),
            ("primary", root.clone(), root.join("primary.yml")),
        ],
        &[],
        &[],
    );
    for (case, target, line) in [
        ("foreign", "constraint:child.child_parent_fk", 4),
        ("primary", "constraint:archive.archive_pkey", 2),
    ] {
        let result = &reports[case];
        assert_eq!(result["exitCode"], 1);
        let rules = result["report"]["rules"].as_array().unwrap();
        assert_eq!(rules.len(), 1, "{rules:?}");
        assert_eq!(rules[0]["target"], target);
        assert_eq!(rules[0]["line"], line);
    }
}

#[test]
fn postgres_group_a_keeps_imported_column_inventory_unknown_when_omitted() {
    let root = super::check_json_snapshot::rules_path(
        "postgres-table-shape",
        "fixture",
        "migration-imported-columns",
    );
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_group_a_imported_columns",
        &[
            ("imported", root.clone(), root.join(".no-mistakes.yml")),
            ("unmatched", root.clone(), root.join("unmatched.yml")),
        ],
        &[],
        &[],
    );
    let report = &reports["imported"]["report"];
    let rules = report["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 4, "{rules:?}");
    for target in [
        "table:t",
        "trigger:tbl_entries.audit",
        "constraint:tbl_entries.tbl_entries_pkey",
        "constraint:tbl_entries.tbl_entries_parent_id_fkey",
    ] {
        assert!(
            rules.iter().any(|finding| finding["target"] == target
                && finding["file"] == "schema.sql"
                && finding["line"] == 9),
            "{rules:?}"
        );
    }
    assert!(report["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|warning| {
            warning
                .as_str()
                .unwrap()
                .contains("postgres-table-shape skipped checks")
        }));
    let report = &reports["unmatched"]["report"];
    assert!(report["rules"].as_array().unwrap().is_empty(), "{report}");
    assert!(report["warnings"][0]
        .as_str()
        .unwrap()
        .contains("matched no migration files"));
}
