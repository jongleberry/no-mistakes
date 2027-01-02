use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn transaction_control_statement_policy_check_json_snapshot() {
    let rule = "postgres-sql-statement-policy";
    let root = rules_path(rule, "fixture", "transaction-control");
    let cases = [
        ("group", "txn-control-group.yml"),
        ("begin_commit", "txn-control-begin-commit.yml"),
        ("only_begin", "txn-control-only-begin.yml"),
        (
            "only_start_transaction",
            "txn-control-only-start-transaction.yml",
        ),
        ("only_commit", "txn-control-only-commit.yml"),
        ("only_end", "txn-control-only-end.yml"),
        ("only_rollback", "txn-control-only-rollback.yml"),
        ("only_savepoint", "txn-control-only-savepoint.yml"),
        (
            "only_release_savepoint",
            "txn-control-only-release-savepoint.yml",
        ),
        (
            "only_rollback_to_savepoint",
            "txn-control-only-rollback-to-savepoint.yml",
        ),
        ("embedded", "txn-control-embedded.yml"),
    ]
    .map(|(label, config)| (label, root.clone(), rules_path(rule, "configs", config)));
    let reports = assert_saved_fixture_report(
        "postgres_sql_statement_policy_transaction_control",
        &cases,
        &[],
        &[],
    );

    for (label, _, _) in cases {
        let case = &reports[label];
        assert_eq!(case["exitCode"], 1, "{label}: {case}");
        let findings = case["report"]["rules"].as_array().unwrap();
        assert!(!findings.is_empty(), "{label}: {case}");
        assert!(
            findings.iter().all(|finding| {
                finding["rule"] == rule
                    && finding["file"] != "scripts/manual_backfill.sql"
                    && finding["message"]
                        .as_str()
                        .unwrap()
                        .contains("migration runner already owns the transaction")
            }),
            "{label}: {case}"
        );
    }

    let group_findings = reports["group"]["report"]["rules"].as_array().unwrap();
    assert_eq!(group_findings.len(), 10, "{group_findings:?}");
    assert_eq!(
        reports["group"]["report"]["advisories"],
        serde_json::json!([])
    );

    let begin_commit = reports["begin_commit"]["report"]["rules"]
        .as_array()
        .unwrap();
    let mut begin_commit_sites: Vec<_> = begin_commit
        .iter()
        .map(|f| {
            (
                f["file"].as_str().unwrap(),
                f["line"].as_u64().unwrap(),
                f["target"].as_str().unwrap(),
            )
        })
        .collect();
    begin_commit_sites.sort_unstable();
    assert_eq!(
        begin_commit_sites,
        [
            ("migrations/001_begin_commit.sql", 1, "BEGIN"),
            ("migrations/001_begin_commit.sql", 14, "COMMIT"),
            ("migrations/002_all_kinds.sql", 5, "BEGIN"),
            ("migrations/002_all_kinds.sql", 10, "COMMIT"),
        ]
    );

    for (label, kind, expected_count) in [
        ("only_begin", "BEGIN", 2),
        ("only_start_transaction", "START TRANSACTION", 1),
        ("only_commit", "COMMIT", 2),
        ("only_end", "END", 1),
        ("only_rollback", "ROLLBACK", 1),
        ("only_savepoint", "SAVEPOINT", 1),
        ("only_release_savepoint", "RELEASE SAVEPOINT", 1),
        ("only_rollback_to_savepoint", "ROLLBACK TO SAVEPOINT", 1),
    ] {
        let findings = reports[label]["report"]["rules"].as_array().unwrap();
        assert_eq!(findings.len(), expected_count, "{label}: {findings:?}");
        assert!(
            findings.iter().all(|f| f["target"] == kind),
            "{label}: {findings:?}"
        );
    }

    let embedded_findings = reports["embedded"]["report"]["rules"].as_array().unwrap();
    assert_eq!(
        embedded_findings
            .iter()
            .filter(|f| f["file"] == "src/runner.ts")
            .map(|f| (f["line"].as_u64().unwrap(), f["target"].as_str().unwrap()))
            .collect::<Vec<_>>(),
        [(4, "BEGIN"), (6, "COMMIT")]
    );
}

#[test]
fn single_statement_transactions_check_json_snapshot() {
    let rule = "postgres-sql-statement-policy";
    let cases = [
        ("enabled", "single-transaction", "single-transaction.yml"),
        (
            "disabled",
            "single-transaction",
            "single-transaction-disabled.yml",
        ),
        ("utility", "utility-transactions", "single-transaction.yml"),
        ("xml", "scoped-xml-transaction", "single-transaction.yml"),
    ]
    .map(|(label, fixture, config)| {
        (
            label,
            rules_path(rule, "fixture", fixture),
            rules_path(rule, "configs", config),
        )
    });
    let reports = assert_saved_fixture_report(
        "postgres_sql_statement_policy_single_transaction",
        &cases,
        &[],
        &[],
    );
    let transaction_lines = |case: &str| {
        let mut lines = reports[case]["report"]["advisories"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|finding| finding["target"] == "single-statement-transaction")
            .map(|finding| finding["line"].as_u64().unwrap())
            .collect::<Vec<_>>();
        lines.sort_unstable();
        lines
    };
    assert_eq!(transaction_lines("enabled"), [2, 6, 44, 45]);
    assert_eq!(transaction_lines("utility"), [6, 9]);
    assert_eq!(transaction_lines("xml"), [11]);
    assert_eq!(reports["enabled"]["exitCode"], 0);
    assert!(transaction_lines("disabled").is_empty());
}

#[test]
fn query_plan_evidence_check_json_snapshot() {
    let rule = "postgres-sql-statement-policy";
    let root = rules_path(rule, "fixture", "plan-evidence");
    let reports = assert_saved_fixture_report(
        "postgres_sql_statement_policy_plan_evidence",
        &[
            ("evidence", "plan-evidence.yml"),
            ("missing_directory", "plan-evidence-distinct.yml"),
            ("empty_shapes", "plan-evidence-empty.yml"),
            ("outside", "plan-evidence-outside.yml"),
            ("absolute", "plan-evidence-absolute.yml"),
            ("root", "plan-evidence-root.yml"),
            ("recovery", "plan-evidence-recovery.yml"),
        ]
        .map(|(label, config)| (label, root.clone(), rules_path(rule, "configs", config))),
        &[],
        &[],
    );
    let findings = reports["evidence"]["report"]["rules"].as_array().unwrap();
    let mut lines: Vec<_> = findings
        .iter()
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect();
    lines.sort_unstable();
    assert_eq!(lines, [6, 8, 10, 12, 18, 21, 24]);
    assert_eq!(reports["root"]["exitCode"], 0);
    let recovery = reports["recovery"]["report"]["rules"].as_array().unwrap();
    assert!(recovery
        .iter()
        .any(|finding| finding["target"] == "SELEC 1"));
    let untokenizable = recovery
        .iter()
        .find(|finding| {
            finding["file"] == "recovery-sql/unterminated.sql"
                && finding["target"] == "plan-evidence"
        })
        .unwrap();
    assert_eq!(untokenizable["line"], 2);
    assert!(untokenizable["message"]
        .as_str()
        .unwrap()
        .contains("cannot be verified"));
    let mut locations: Vec<_> = recovery
        .iter()
        .filter(|finding| finding["target"] == "plan-evidence")
        .map(|finding| {
            (
                finding["file"].as_str().unwrap(),
                finding["line"].as_u64().unwrap(),
            )
        })
        .collect();
    locations.sort_unstable();
    assert_eq!(
        locations,
        [
            ("recovery-sql/forms.sql", 1),
            ("recovery-sql/forms.sql", 2),
            ("recovery-sql/trailing.sql", 3),
            ("recovery-sql/unterminated.sql", 2),
        ]
    );
    for invalid in ["empty_shapes", "outside", "absolute"] {
        assert_eq!(reports[invalid]["exitCode"], 2, "{invalid}");
    }
}

#[test]
fn postgres_sql_statement_policy_atomic_case_check_json_snapshot() {
    let rule = "postgres-sql-statement-policy";
    assert_saved_fixture_report(
        "postgres_sql_statement_policy_atomic_case",
        &[(
            "case_operands",
            rules_path(rule, "fixture", "atomic-case"),
            rules_path(rule, "configs", "nested-policy.yml"),
        )],
        &[],
        &[],
    );
}

#[test]
fn nested_postgres_statement_policy_check_json_snapshot() {
    let rule = "postgres-sql-statement-policy";
    let reports = assert_saved_fixture_report(
        "postgres_sql_statement_policy_nested",
        &[(
            "routines",
            rules_path(rule, "fixture", "nested-policy"),
            rules_path(rule, "configs", "nested-policy.yml"),
        )],
        &[],
        &[],
    );
    let mut sites: Vec<_> = reports["routines"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            (
                finding["file"].as_str().unwrap(),
                finding["line"].as_u64().unwrap(),
                finding["target"].as_str().unwrap(),
            )
        })
        .collect();
    sites.sort_unstable();
    assert_eq!(
        sites,
        [
            ("migrations/001.sql", 3, "ALTER TABLE"),
            ("migrations/001.sql", 8, "ALTER TABLE"),
            ("migrations/001.sql", 13, "COMMIT"),
            ("migrations/001.sql", 14, "COMMIT"),
            ("migrations/001.sql", 15, "ROLLBACK"),
            ("migrations/001.sql", 16, "ROLLBACK"),
            ("migrations/002_atomic_only.sql", 3, "ALTER TABLE"),
            ("migrations/003_policy_children.sql", 3, "DROP TABLE"),
            ("migrations/003_policy_children.sql", 5, "TRUNCATE"),
            ("migrations/003_policy_children.sql", 6, "TRUNCATE"),
            ("migrations/003_policy_children.sql", 7, "COMMIT"),
            ("migrations/003_policy_children.sql", 8, "COMMIT"),
            ("migrations/003_policy_children.sql", 9, "ROLLBACK"),
            ("migrations/003_policy_children.sql", 10, "ROLLBACK"),
            ("migrations/004_procedural_atomic.sql", 5, "ALTER TABLE"),
            ("migrations/004_procedural_atomic.sql", 6, "ROLLBACK"),
            ("migrations/005_copy_atomic.sql", 9, "ALTER TABLE"),
            ("migrations/006_atomic_policy_heads.sql", 3, "ALTER TABLE"),
            ("migrations/006_atomic_policy_heads.sql", 4, "ALTER TABLE"),
            ("migrations/006_atomic_policy_heads.sql", 13, "ALTER TABLE"),
            (
                "migrations/007_atomic_terminal_labels.sql",
                1,
                "CREATE PROCEDURE clear_work_tables() LANGUAGE SQL BEGIN",
            ),
            ("migrations/007_atomic_terminal_labels.sql", 6, "TRUNCATE"),
            ("migrations/007_atomic_terminal_labels.sql", 7, "TRUNCATE"),
            (
                "migrations/008_deep_atomic_terminal_label.sql",
                1,
                "CREATE PROCEDURE deeply_wrapped_work() LANGUAGE SQL BEGIN",
            ),
            (
                "migrations/008_deep_atomic_terminal_label.sql",
                5,
                "TRUNCATE"
            ),
            (
                "migrations/008_deep_atomic_terminal_label.sql",
                6,
                "TRUNCATE"
            ),
            ("migrations/009_procedural_case_atomic.sql", 6, "DROP TABLE"),
            ("migrations/010_case_when_list.sql", 4, "DROP TABLE"),
            ("migrations/011_if_nested_case.sql", 6, "DROP TABLE"),
            ("migrations/011_if_nested_case.sql", 11, "DROP TABLE"),
            ("migrations/012_deep_searched_case.sql", 4, "DROP TABLE"),
            (
                "migrations/013_atomic_generated_column.sql",
                3,
                "ALTER TABLE"
            ),
            (
                "migrations/013_atomic_generated_column.sql",
                4,
                "ALTER TABLE"
            ),
            (
                "migrations/013_atomic_generated_column.sql",
                5,
                "ALTER TABLE"
            ),
            (
                "migrations/013_atomic_generated_column.sql",
                6,
                "ALTER TABLE"
            ),
            ("migrations/014_while_atomic.sql", 6, "DROP TABLE"),
            ("migrations/015_foreach_atomic.sql", 7, "DROP TABLE"),
            (
                "migrations/016_atomic_similar_and_loop_alias.sql",
                5,
                "TRUNCATE"
            ),
            (
                "migrations/016_atomic_similar_and_loop_alias.sql",
                14,
                "DROP TABLE"
            ),
            ("src/runner.ts", 4, "unanalyzable-sql"),
            ("src/runner.ts", 7, "COMMIT"),
            ("src/runner.ts", 8, "COMMIT"),
            ("src/runner.ts", 9, "ROLLBACK"),
            ("src/runner.ts", 10, "ROLLBACK"),
        ]
    );
}

#[test]
fn postgres_sql_statement_policy_labeled_setting_partition_review_check_json_snapshot() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/schema-supplement/foreign-partition");
    let reports = assert_saved_fixture_report(
        "postgres_sql_statement_policy_labeled_setting",
        &[(
            "labeled-setting",
            root.clone(),
            root.join("labeled-setting.yml"),
        )],
        &[],
        &[],
    );
    let mut lines: Vec<_> = reports["labeled-setting"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect();
    lines.sort_unstable();
    assert_eq!(lines, [4, 11, 17, 28, 36, 48, 61, 68, 75, 85, 96]);
}

#[test]
fn labeled_block_statement_and_clause_check_json_snapshot() {
    let root = rules_path("postgres-sql-statement-policy", "fixture", "labeled-blocks");
    let reports = assert_saved_fixture_report(
        "postgres_sql_statement_policy_labeled_blocks",
        &[("policy", root.clone(), root.join("policy.yml"))],
        &[],
        &[],
    );
    let findings = reports["policy"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 2);
    assert!(findings.iter().any(|f| f["target"] == "CREATE SCHEMA"));
    assert!(findings
        .iter()
        .any(|f| f["target"] == "clause:create-extension-version"));
}

#[test]
fn embedded_plan_evidence_check_json_snapshot() {
    let root = rules_path("postgres-sql-statement-policy", "fixture", "embedded-plans");
    let reports = assert_saved_fixture_report(
        "postgres_sql_statement_policy_embedded_plans",
        &[
            "aliases",
            "policy",
            "duplicate",
            "invalid",
            "empty",
            "unsafe",
            "repeated",
            "unconfigured",
        ]
        .map(|name| (name, root.clone(), root.join(format!("{name}.yml")))),
        &[],
        &[],
    );
    assert_eq!(
        reports["policy"]["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
}

#[test]
fn embedded_plan_verdicts_check_json_snapshot() {
    let root = rules_path("postgres-sql-statement-policy", "fixture", "embedded-plans");
    assert_saved_fixture_report(
        "postgres_sql_statement_policy_embedded_verdicts",
        &[("advise", root.clone(), root.join("advise.yml"))],
        &[],
        &["--include-sql-verdicts"],
    );
}

#[test]
fn embedded_plan_identity_check_json_snapshot() {
    let root = rules_path("postgres-sql-statement-policy", "fixture", "embedded-plans");
    let reports = assert_saved_fixture_report(
        "postgres_sql_statement_policy_embedded_identity",
        &[("variants", root.clone(), root.join("variants.yml"))],
        &[],
        &[],
    );
    assert_eq!(
        reports["variants"]["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        5
    );
}

#[test]
fn member_receiver_types_check_json_snapshot() {
    let rule = "postgres-sql-statement-policy";
    assert_saved_fixture_report(
        "postgres_member_receiver_types",
        &[
            ("shapes", "member-shapes", "member-shapes.yml"),
            ("entry", "member-entry", "member-shapes.yml"),
            ("controls", "member-shape-controls", "member-shapes.yml"),
            ("package", "member-package", "member-package.yml"),
            ("control", "member-control", "member-review.yml"),
            ("rhs", "assignment-rhs", "member-review.yml"),
            ("immediate", "immediate-arguments", "member-review.yml"),
            ("replacement", "member-replacement", "member-review.yml"),
            ("review", "member-review", "member-review.yml"),
            ("edges", "member-edges", "member-types.yml"),
            ("parameters", "member-types", "member-types.yml"),
            ("nullable", "member-nullable", "member-types.yml"),
            ("workspace", "member-workspace", "member-workspace.yml"),
            ("forwarded", "member-forwarded", "member-forwarded.yml"),
            ("disposable", "member-disposable", "member-disposable.yml"),
        ]
        .map(|(name, fixture, config)| {
            (
                name,
                rules_path(rule, "fixture", fixture),
                rules_path(rule, "configs", config),
            )
        }),
        &[],
        &[],
    );
}
