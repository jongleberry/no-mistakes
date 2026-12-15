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

#[test]
fn guarded_view_rename_preserves_other_source_checks() {
    use crate::check_json_snapshot::{assert_saved_fixture_report, rules_path};

    let root = rules_path("postgres-table-shape", "fixture", "guarded-view-rename");
    let cases = [
        ("renamed", ".no-mistakes.yml"),
        ("skipped", "skipped.yml"),
        ("unrelated", "unrelated.yml"),
        ("changed_join", "changed-join.yml"),
        ("occupied", "occupied.yml"),
        ("freed", "freed.yml"),
        ("cascade", "cascade.yml"),
        ("moved", "moved.yml"),
        ("natural", "natural.yml"),
        ("missing_key", "keys.yml"),
        ("complete_keys", "complete.yml"),
        ("merged", "merged.yml"),
        ("merged_renamed", "merged-renamed.yml"),
        ("using", "using.yml"),
        ("later_column", "later-column.yml"),
        ("bare_later", "bare-later.yml"),
        ("bare_row", "bare-row.yml"),
        ("qualified_row", "qualified-row.yml"),
        ("grouped", "grouped.yml"),
        ("wrong_owner", "wrong-owner.yml"),
        ("predicate", "predicate.yml"),
        ("rows", "rows.yml"),
        ("alias", "alias.yml"),
        ("alias_shadow", "alias-shadow.yml"),
        ("unchanged", "unchanged.yml"),
        ("relocated", "relocated.yml"),
        ("late_arrival", "late-arrival.yml"),
        ("unmoved", "unmoved.yml"),
        ("shadowed", "shadowed.yml"),
    ]
    .map(|(case, config)| (case, root.clone(), root.join(config)));
    let report = assert_saved_fixture_report("postgres_guarded_view_rename", &cases, &[], &[]);
    for case in ["alias", "unchanged", "rows", "bare_row", "qualified_row", "later_column", "grouped"] {
        assert_eq!(report[case]["report"]["rules"][1]["target"], "column:notes.source_v2");
    }
    for case in ["alias", "unchanged", "relocated", "renamed", "skipped", "rows", "freed", "moved", "natural", "complete_keys", "merged", "merged_renamed"] {
        assert_eq!(report[case]["report"]["rules"][0]["target"], "column:items.note");
    }
    for case in ["late_arrival", "alias_shadow", "unmoved", "unrelated", "changed_join", "occupied", "predicate", "shadowed", "cascade", "using", "bare_later", "wrong_owner", "missing_key"] {
        let message = report[case]["report"]["rules"][0]["message"].as_str().unwrap();
        assert!(message.contains("could not prove this view definition"), "{report}");
    }
}

#[test]
fn creation_view_reads_check_json_snapshot() {
    use crate::check_json_snapshot::{assert_saved_fixture_report, rules_path};

    let root = rules_path("postgres-table-shape", "fixture", "creation-view-reads");
    let report = assert_saved_fixture_report(
        "postgres_creation_view_reads",
        &[("matching", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let targets: std::collections::BTreeSet<_> = report["matching"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|rule| rule["target"].as_str().unwrap())
        .collect();
    assert_eq!(
        targets,
        std::collections::BTreeSet::from([
            "column:events.later",
            "column:owners.label",
            "column:pg_jobs.added"
        ])
    );
}

#[test]
fn natural_filter_reads_check_json_snapshot() {
    use crate::check_json_snapshot::{assert_saved_fixture_report, rules_path};

    let root = rules_path("postgres-table-shape", "fixture", "natural-filter-reads");
    let report = assert_saved_fixture_report(
        "postgres_natural_filter_reads",
        &[("matching", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let rules = report["matching"]["report"]["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 2, "{report}");
    assert_eq!(rules[0]["target"], "column:owners.label");
    assert_eq!(rules[1]["target"], "column:events.label");
}
