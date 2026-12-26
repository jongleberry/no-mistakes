use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};
use super::cli_postgres_snapshot_lock_written_rows::snapshot;

#[test]
fn postgres_lock_written_rows_catalog_reconciliation_check_json_snapshot() {
    let rule = "postgres-lock-written-rows-only";
    let root = rules_path(rule, "fixture", "mixed-ddl-trigger");
    let cases = [
        ("complete", "mixed-ddl-trigger-complete.yml"),
        ("ordering", "mixed-ddl-trigger-ordering.yml"),
        ("ignored_check", "mixed-ddl-trigger-ignored-check.yml"),
    ]
    .map(|(name, config)| (name, root.clone(), rules_path(rule, "configs", config)));
    let report = assert_saved_fixture_report(
        "postgres_lock_written_rows_catalog_reconciliation",
        &cases,
        &[],
        &[],
    );
    assert_eq!(report["complete"]["exitCode"], 0);
    assert_eq!(
        report["ordering"]["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(report["ordering"]["report"]["rules"][0]["line"], 11);
    assert_eq!(report["ignored_check"]["exitCode"], 0);
}

#[test]
fn postgres_lock_written_rows_ddl_check_json_snapshot() {
    snapshot(
        "postgres_lock_written_rows_ddl",
        &[
            ("related", "ddl-related", "checks-fail.yml"),
            ("guard", "ddl-guard", "checks-fail.yml"),
            ("catalog", "ddl-catalog", "ddl-catalog.yml"),
            ("negative", "ddl-negative", "checks-fail.yml"),
            ("uncertain", "ddl-uncertain", "checks-fail.yml"),
            ("dynamic_identifiers", "ddl-dynamic", "ddl-dynamic.yml"),
        ],
    );
}

#[test]
fn postgres_lock_written_rows_trigger_writes_check_json_snapshot() {
    let report = snapshot(
        "postgres_lock_written_rows_trigger_writes",
        &[
            ("trigger_effects", "trigger-writes", "trigger-writes.yml"),
            ("without_catalog", "trigger-writes", "checks-fail.yml"),
            (
                "excluded_catalog",
                "trigger-writes",
                "trigger-catalog-excluded.yml",
            ),
            (
                "missing_catalog",
                "trigger-writes",
                "trigger-catalog-missing.yml",
            ),
            ("depth_bound", "trigger-depth", "trigger-writes.yml"),
            ("upsert", "trigger-upsert", "trigger-writes.yml"),
            ("merge", "trigger-merge", "trigger-writes.yml"),
            (
                "merge_invalid",
                "trigger-merge",
                "trigger-merge-invalid.yml",
            ),
            ("composite", "trigger-composite", "trigger-writes.yml"),
            (
                "dynamic_setting",
                "trigger-dynamic-setting",
                "trigger-writes.yml",
            ),
            (
                "replication_role",
                "trigger-replication-role",
                "trigger-writes.yml",
            ),
        ],
    );
    let merge = report["merge"]["report"]["rules"].as_array().unwrap();
    assert_eq!(merge.len(), 1);
    assert_eq!(merge[0]["line"], 6);
    let incomplete = report["merge_invalid"]["report"]["incomplete"]
        .as_array()
        .unwrap();
    assert_eq!(incomplete.len(), 1);
}

#[test]
fn postgres_lock_written_rows_parameter_transactions_check_json_snapshot() {
    let report = snapshot(
        "postgres_lock_written_rows_parameter_transactions",
        &[
            (
                "disabled",
                "parameter-transactions",
                "parameter-transactions-disabled.yml",
            ),
            (
                "enabled",
                "parameter-transactions",
                "parameter-transactions.yml",
            ),
            (
                "no_catalog",
                "parameter-transactions",
                "parameter-transactions-no-catalog.yml",
            ),
        ],
    );
    let advisories = report["enabled"]["report"]["advisories"]
        .as_array()
        .unwrap();
    let has_advisory = |line: u64| advisories.iter().any(|advisory| advisory["line"] == line);
    for line in [5, 12, 97, 102, 130, 170, 180, 185, 231, 246, 275, 282] {
        assert!(!has_advisory(line), "expected a proof for line {line}");
    }
    for line in [
        17, 21, 107, 112, 117, 123, 136, 143, 149, 155, 160, 165, 175, 191, 198, 220, 225, 238,
        252, 257, 262, 268, 286, 291, 296, 301, 306,
    ] {
        assert!(has_advisory(line), "expected an abstention for line {line}");
    }
    let advisory_lines: Vec<_> = report["no_catalog"]["report"]["advisories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|advisory| advisory["line"].as_u64().unwrap())
        .collect();
    for line in [
        5, 175, 191, 198, 220, 225, 238, 252, 257, 262, 268, 286, 291, 296, 301, 306,
    ] {
        assert!(
            advisory_lines.contains(&line),
            "expected an abstention for line {line}"
        );
    }
    for line in [130, 180, 185, 203, 208, 213, 231, 246, 275, 282] {
        assert!(
            !advisory_lines.contains(&line),
            "expected a proof for line {line}"
        );
    }
}

#[test]
fn postgres_lock_written_rows_membership_followups_check_json_snapshot() {
    let reports = snapshot(
        "postgres_lock_written_rows_membership_followups",
        &[(
            "membership",
            "membership-followups",
            "parameter-transactions-no-catalog.yml",
        )],
    );
    let report = &reports["membership"]["report"];
    let advisories = report["advisories"].as_array().unwrap();
    let mut lines: Vec<_> = advisories
        .iter()
        .map(|finding| {
            assert_eq!(finding["target"], "unanalyzable");
            finding["line"].as_u64().unwrap()
        })
        .collect();
    lines.sort_unstable();
    assert_eq!(lines, [10, 16, 28, 34]);
    assert!(report["rules"].as_array().unwrap().is_empty());
}

#[test]
fn postgres_schema_replay_group_b_and_f_check_json_snapshot() {
    let root = rules_path(
        "postgres-lock-written-rows-only",
        "fixture",
        "schema-replay",
    );
    let report = assert_saved_fixture_report(
        "postgres_schema_replay_group_b_and_f",
        &[
            (
                "migration_only",
                root.clone(),
                root.join(".no-mistakes.yml"),
            ),
            (
                "opaque_and_excluded_catalog",
                root.clone(),
                root.join("opaque.yml"),
            ),
            (
                "opaque_report",
                root.clone(),
                root.join("opaque-report.yml"),
            ),
            (
                "opaque_ignore",
                root.clone(),
                root.join("opaque-ignore.yml"),
            ),
            (
                "unrelated_index_gap",
                root.clone(),
                root.join("unrelated-index-gap.yml"),
            ),
            (
                "conditional_routine",
                root.clone(),
                root.join("conditional-routine.yml"),
            ),
            (
                "conditional_routine_error",
                root.clone(),
                root.join("conditional-routine-error.yml"),
            ),
            (
                "scoped_and_restored_routines",
                root.clone(),
                root.join("scoped-and-restored-routines.yml"),
            ),
            (
                "routine_moves_and_path",
                root.clone(),
                root.join("routine-moves-and-path.yml"),
            ),
            (
                "routine_path_scope",
                root.clone(),
                root.join("routine-path-scope.yml"),
            ),
        ],
        &[],
        &[],
    );
    let checked = &report["migration_only"]["report"];
    let rules = checked["rules"].as_array().unwrap();
    for rule in [
        "postgres-duplicate-function-body",
        "postgres-column-requires-trigger",
        "postgres-materialized-view-shape",
    ] {
        assert!(
            rules.iter().any(|finding| {
                finding["rule"] == rule && finding["file"] == "migrations/01_accounts.sql"
            }),
            "{rule}: {checked}"
        );
    }
    assert!(
        rules.iter().any(|finding| {
            finding["target"] == "materialized-view:public.report_clock"
                && finding["message"]
                    .as_str()
                    .unwrap()
                    .contains("usable, nonpartial unique index")
        }),
        "{checked}"
    );
    assert!(
        checked["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| { warning.as_str().unwrap().contains("public.report_clock") }),
        "{checked}"
    );
    let lock_findings: Vec<_> = rules
        .iter()
        .filter(|finding| finding["rule"] == "postgres-lock-written-rows-only")
        .collect();
    assert_eq!(lock_findings.len(), 2, "{checked}");
    assert!(lock_findings.iter().any(|finding| {
        finding["line"] == 11 && finding["target"] == "row-lock-unwritten-relation"
    }));
    assert!(lock_findings
        .iter()
        .any(|finding| { finding["line"] == 28 && finding["target"] == "table-lock" }));
    let advisories = checked["advisories"].as_array().unwrap();
    assert_eq!(advisories.len(), 1, "{checked}");
    assert!(advisories[0]["target"]
        .as_str()
        .unwrap()
        .contains("guard-exists-lock"));
    let opaque_report = &report["opaque_and_excluded_catalog"]["report"];
    assert!(opaque_report.get("incomplete").is_none(), "{opaque_report}");
    assert!(
        !opaque_report["rules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|finding| {
                finding["message"]
                    .as_str()
                    .unwrap()
                    .contains("stale allow entry")
            }),
        "{opaque_report}"
    );
    let warnings = opaque_report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 2, "{opaque_report}");
    assert!(
        warnings
            .iter()
            .any(|warning| warning.as_str().unwrap().contains("unknown.sql:1")),
        "{opaque_report}"
    );
    assert_eq!(report["opaque_report"]["exitCode"], 1);
    assert!(
        report["opaque_report"]["report"]["incomplete"][0]["message"]
            .as_str()
            .unwrap()
            .contains("unknown.sql:1")
    );
    assert_eq!(report["opaque_ignore"]["exitCode"], 0);
    assert_eq!(report["unrelated_index_gap"]["exitCode"], 0);
    assert_eq!(report["conditional_routine"]["exitCode"], 1);
    assert_eq!(report["scoped_and_restored_routines"]["exitCode"], 0);
    assert_eq!(report["routine_moves_and_path"]["exitCode"], 1);
    let scoped_path = &report["routine_path_scope"]["report"];
    assert!(scoped_path.get("incomplete").is_none(), "{scoped_path}");
    assert_eq!(
        scoped_path["rules"].as_array().unwrap().len(),
        2,
        "{scoped_path}"
    );
    assert_eq!(
        report["routine_moves_and_path"]["report"]["rules"],
        serde_json::json!([])
    );
    let moved_gaps = report["routine_moves_and_path"]["report"]["incomplete"][0]["message"]
        .as_str()
        .unwrap();
    for line in [9, 10, 23] {
        assert!(
            moved_gaps.contains(&format!("routine-moves-and-path.sql:{line}:")),
            "{moved_gaps}"
        );
    }
    let routine_gap = report["conditional_routine"]["report"]["incomplete"][0]["message"]
        .as_str()
        .unwrap();
    assert!(
        routine_gap.contains("conditional-routine.sql:"),
        "{routine_gap}"
    );
    assert!(!routine_gap.contains("index-gap.sql"), "{routine_gap}");
    assert!(routine_gap.contains("unknown search_path"), "{routine_gap}");
    assert!(
        !routine_gap.contains("99_unknown_trigger.sql"),
        "{routine_gap}"
    );
    assert!(!report["opaque_ignore"]["report"]
        .to_string()
        .contains("unknown.sql"));
    assert!(
        warnings.iter().any(|warning| warning
            .as_str()
            .unwrap()
            .contains("trigger function cannot be resolved")),
        "{opaque_report}"
    );
}
