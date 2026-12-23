use std::path::PathBuf;
use std::process::Command;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/fixture")
}

#[test]
fn postgres_supplement_offline_bounded_proves_immediate_primary_key_only() {
    let root = fixture();
    let ok = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join("offline-bounded-pk.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert_eq!(ok.status.code(), Some(0));
    let ok_report: serde_json::Value = serde_json::from_slice(&ok.stdout).unwrap();
    assert_eq!(ok_report["rules"], serde_json::json!([]));

    let unbounded = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join("offline-bounded-unbounded.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert_eq!(unbounded.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&unbounded.stdout).unwrap();
    let targets: Vec<_> = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["rule"] == "postgres-bounded-statements")
        .map(|row| row["target"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        targets,
        vec![
            "table:public.accounts".to_string(),
            "table:public.deferred_accounts".to_string()
        ]
    );
}

#[test]
fn postgres_migration_query_rules_run_without_a_catalog() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-migration-query-rules/fixture");
    let report = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_migration_query_rules",
        &[("migration-only", root, PathBuf::new())],
        &[],
        &[],
    );
    let result = &report["migration-only"];
    assert_eq!(result["exitCode"], 1, "{result}");
    let checked = &result["report"];
    let rules = checked["rules"].as_array().unwrap();
    for rule in [
        "postgres-bounded-statements",
        "postgres-explicit-columns",
        "postgres-lock-ordering",
        "postgres-no-duplicate-keyed-lookups",
        "postgres-no-transformed-uuid-predicates",
        "postgres-redundant-index",
        "postgres-required-predicates",
    ] {
        assert!(
            rules.iter().any(|finding| finding["rule"] == rule),
            "{rule}: {checked}"
        );
    }
}

#[test]
fn postgres_migration_uuid_verdict_abstains_on_unobserved_expression_index() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-migration-query-rules/fixture");
    let args = [
        "--include-sql-verdicts",
        "--only",
        "postgres-no-transformed-uuid-predicates",
    ];
    for (effort, snapshot) in [
        ("max", "postgres_migration_uuid_verdict"),
        ("low", "postgres_migration_uuid_verdict_low"),
    ] {
        let report = super::check_json_snapshot::assert_saved_fixture_report(
            snapshot,
            &[("migration-only", root.clone(), PathBuf::new())],
            &[],
            &[args.as_slice(), &["--effort", effort]].concat(),
        );
        assert_eq!(report["migration-only"]["exitCode"], 1, "{report}");
        let checked = &report["migration-only"]["report"];
        let verdicts = checked["sqlVerdicts"].as_array().unwrap();
        assert_eq!(verdicts.len(), 2, "{checked}");
        assert!(
            verdicts.iter().all(|verdict| {
                verdict["status"] == "abstain"
                    && verdict["residualReasons"]
                        == serde_json::json!(["unobserved-expression-index-state"])
            }),
            "{checked}"
        );
    }
}

#[test]
fn postgres_idempotent_guard_keeps_unrelated_query_findings() {
    let root = idempotent_guard_fixture();
    super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_idempotent_guard_queries",
        &[
            ("matched", root.clone(), PathBuf::new()),
            ("mismatched", root.clone(), root.join("conditional.yml")),
            (
                "multiple-actions",
                root.clone(),
                root.join("multi-action.yml"),
            ),
        ],
        &[],
        &[],
    );
}

#[test]
fn postgres_idempotent_guard_keeps_catalog_fallback_for_unscoped_gaps() {
    let root = idempotent_guard_fixture();
    let cases = [
        "untracked-layout",
        "unknown-target",
        "observed-fallback",
        "uncertain",
    ]
    .map(|case| (case, root.clone(), root.join(format!("{case}.yml"))));
    check_cases("postgres_idempotent_guard_catalog_fallback", &cases);
}

fn idempotent_guard_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-idempotent-guards/fixture")
}
#[test]
fn postgres_view_binding_follow_ups_check_json_snapshot() {
    let root = idempotent_guard_fixture();
    let cases = [
        "replay-bare",
        "replay-qualified",
        "replay-late",
        "replay-shadowed-check",
        "replay-policy",
        "replay-column",
        "replay-retry",
        "follow-up-view-cascade",
        "follow-up-view-cascade-candidates",
        "follow-up-view-cascade-root",
        "follow-up-view-cascade-table",
        "follow-up-view-chain",
        "follow-up-view-create",
        "follow-up-view-guarded-source",
        "follow-up-view-kind",
        "follow-up-view-late-source",
        "follow-up-view-qualified",
        "follow-up-view-rename",
        "follow-up-view-rename-cascade",
    ]
    .map(|case| (case, root.clone(), root.join(format!("{case}.yml"))));
    let result = check_cases("postgres_view_binding_follow_ups", &cases);
    for (case, target) in [
        ("replay-bare", "table:control"),
        ("replay-late", "table:control"),
        ("replay-policy", "table:control"),
        ("replay-shadowed-check", "table:control"),
        ("replay-column", "table:moved"),
        ("replay-retry", "table:child_view"),
        ("follow-up-view-cascade", "table:sample_view"),
        ("follow-up-view-cascade-root", "table:confirmed_moved"),
        ("follow-up-view-chain", "table:earlier"),
        ("follow-up-view-create", "table:samples"),
        ("follow-up-view-qualified", "table:sample_view"),
        ("follow-up-view-rename-cascade", "table:moved"),
    ] {
        let findings = result[case]["report"]["rules"].as_array().unwrap();
        assert_eq!(findings.len(), 1, "{case}: {findings:?}");
        assert_eq!(findings[0]["target"], target);
    }
    for case in ["follow-up-view-kind", "follow-up-view-late-source"] {
        assert_eq!(result[case]["exitCode"], 0, "{case}: {result}");
        assert_eq!(result[case]["report"]["rules"], serde_json::json!([]));
    }
    // No uncertain relation is judged, but a replay that proves no table says so.
    for case in ["follow-up-view-cascade-table", "follow-up-view-rename"] {
        let findings = result[case]["report"]["rules"].as_array().unwrap();
        assert_eq!(findings.len(), 1, "{case}: {findings:?}");
        assert_eq!(findings[0]["file"], format!("{case}.yml"));
    }
    let qualified = &result["replay-qualified"]["report"]["rules"];
    assert_eq!(qualified.as_array().unwrap().len(), 2);
    assert_eq!(qualified[0]["target"], "table:v");
    assert_eq!(qualified[1]["target"], "table:control");
    assert!(result["replay-late"]["report"]["warnings"][0]
        .as_str()
        .unwrap()
        .contains("skipped public.child_view"));
    let warnings = &result["follow-up-view-cascade-table"]["report"]["warnings"];
    assert_eq!(warnings.as_array().unwrap().len(), 1);
}

#[test]
fn postgres_idempotent_guard_dependent_index_drops_check_json_snapshot() {
    let root = idempotent_guard_fixture();
    let cases = [
        "dependent-index-drops",
        "dependent-index-drops-parent-only",
        "dependent-index-drops-unresolved",
    ]
    .map(|case| (case, root.clone(), root.join(format!("{case}.yml"))));
    let report = check_cases("postgres_dependent_index_drops", &cases);
    let scoped = &report["dependent-index-drops"];
    assert_eq!(scoped["exitCode"], 1, "{scoped}");
    assert_eq!(scoped["report"]["rules"][0]["target"], "table:volunteers");
    let warning = scoped["report"]["warnings"][0].as_str().unwrap();
    for table in ["bookings", "shipments", "shipments_north", "venues"] {
        assert!(warning.contains(&format!("public.{table} (")), "{scoped}");
    }
    let parent_only = &report["dependent-index-drops-parent-only"];
    assert_eq!(parent_only["exitCode"], 1, "{parent_only}");
    assert_eq!(
        parent_only["report"]["rules"][0]["target"],
        "table:parcels_north"
    );
    let rules = parent_only["report"]["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 9, "{parent_only}");
    assert_eq!(rules[1]["target"], "table:reservations");
    assert_eq!(rules[1]["line"], 10);
    assert_eq!(rules[2]["target"], "table:reservations");
    assert_eq!(rules[2]["line"], 20);
    assert_eq!(rules[3]["target"], "table:reservations");
    assert_eq!(rules[3]["line"], 28);
    assert_eq!(rules[4]["target"], "table:reservations");
    assert_eq!(rules[4]["line"], 35);
    assert_eq!(rules[5]["target"], "table:reservations");
    assert_eq!(rules[5]["line"], 45);
    assert_eq!(rules[6]["target"], "table:reservations");
    assert_eq!(rules[6]["line"], 49);
    assert_eq!(rules[7]["target"], "table:reservations");
    assert_eq!(rules[7]["line"], 53);
    assert_eq!(rules[8]["target"], "table:reservations");
    assert_eq!(rules[8]["line"], 55);
    assert_eq!(
        parent_only["report"]["advisories"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(parent_only["report"]["advisories"][0]["line"], 9);
    let warning = parent_only["report"]["warnings"][0].as_str().unwrap();
    assert!(warning.contains("public.parcels ("));
    assert!(!warning.contains("public.parcels_north"));
    let fallback = &report["dependent-index-drops-unresolved"];
    assert_eq!(fallback["exitCode"], 0, "{fallback}");
    assert_eq!(fallback["report"]["rules"], serde_json::json!([]));
    assert!(fallback["report"]["warnings"][0]
        .as_str()
        .unwrap()
        .starts_with("Skipped postgres-bounded-statements"));
}

#[test]
fn postgres_idempotent_guard_proof_and_json_omissions_check_json_snapshot() {
    let root = idempotent_guard_fixture();
    let cases = [
        "review-guard-user",
        "review-drop-exception",
        "review-conditional-partition",
        "review-partition-rename-inherits",
        "review-replacement-rename",
        "review-replacement-fallback",
        "review-drop-uncaught",
        "review-omitted-json",
    ]
    .map(|case| (case, root.clone(), root.join(format!("{case}.yml"))));
    let result = check_cases("postgres_idempotent_guard_proof_and_json_omissions", &cases);
    for case in [
        "review-guard-user",
        "review-drop-exception",
        "review-conditional-partition",
        "review-replacement-rename",
    ] {
        let report = &result[case]["report"];
        assert_eq!(
            report["rules"].as_array().unwrap().len(),
            1,
            "{case}: {report}"
        );
        assert_eq!(report["rules"][0]["target"], "table:readers");
        assert_eq!(
            report["warnings"].as_array().unwrap().len(),
            1,
            "{case}: {report}"
        );
    }
    let report = &result["review-partition-rename-inherits"]["report"];
    let rules = report["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 2, "{report}");
    assert_eq!(rules[0]["line"], 1, "{report}");
    assert_eq!(rules[1]["line"], 3, "{report}");
    let report = &result["review-replacement-fallback"]["report"];
    let rules = report["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 2, "{report}");
    assert_eq!(rules[0]["line"], 1, "{report}");
    assert_eq!(rules[1]["line"], 4, "{report}");
    assert_eq!(rules[1]["target"], "table:readers");
    let report = &result["review-omitted-json"]["report"];
    assert_eq!(
        report["advisories"].as_array().unwrap().len(),
        1,
        "{report}"
    );
    assert_eq!(report["advisories"][0]["target"], "column:invoices.details");
    let report = &result["review-drop-uncaught"]["report"];
    assert_eq!(report["rules"].as_array().unwrap().len(), 1, "{report}");
    assert_eq!(report["rules"][0]["target"], "table:readers");
    assert_eq!(report["warnings"], serde_json::json!([]));
}

#[test]
fn postgres_idempotent_guard_scoped_catalog_review_check_json_snapshot() {
    let root = idempotent_guard_fixture();
    let result = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_idempotent_guard_scoped_catalog_review",
        &[("migration-only", root.clone(), root.join("review.yml"))],
        &[],
        &[],
    );
    assert_eq!(result["migration-only"]["exitCode"], 1, "{result}");
}

#[test]
fn postgres_idempotent_guard_final_review_check_json_snapshot() {
    let root = idempotent_guard_fixture();
    let cases = [
        "review-omitted-bounds",
        "review-omitted-view-bound",
        "review-wrong-bound-kind",
        "review-replay-gaps",
        "review-scoped-lifecycle",
        "review-noop-view-create",
        "review-possible-view-bounds",
        "review-savepoint-create",
        "review-retired-view-bound",
        "review-retired-materialized-bound",
        "review-conditional-omission",
    ]
    .map(|case| (case, root.clone(), root.join(format!("{case}.yml"))));
    let result = check_cases("postgres_idempotent_guard_final_review", &cases);
    assert!(result["review-omitted-bounds"]["report"]["warnings"][0]
        .as_str()
        .unwrap()
        .contains("public.entries (review-omitted-bounds.sql:9)"));
    for case in ["review-noop-view-create", "review-possible-view-bounds"] {
        assert!(
            result[case]["report"]["rules"]
                .as_array()
                .is_some_and(|findings| findings
                    .iter()
                    .any(|finding| finding["target"] == "table:readers")),
            "{case}: {result}"
        );
    }
    assert_eq!(result["review-scoped-lifecycle"]["exitCode"], 1, "{result}");
    for case in [
        "review-retired-view-bound",
        "review-retired-materialized-bound",
    ] {
        assert!(
            result[case]["report"]["incomplete"].is_array(),
            "{case}: {result}"
        );
    }
}

#[test]
fn postgres_idempotent_guard_final_review_replay_check_json_snapshot() {
    let root = idempotent_guard_fixture();
    let cases = [
        "review-conditional-view-create",
        "review-conditional-view-drop",
        "review-table-rename-kind",
        "review-temp-alter",
        "review-unqualified-view-drop",
    ]
    .map(|case| (case, root.clone(), root.join(format!("{case}.yml"))));
    let report = check_cases("postgres_idempotent_guard_final_review_replay", &cases);
    for (case, _, _) in cases {
        let rules = report[case]["report"]["rules"].as_array().unwrap();
        let targets: Vec<_> = rules
            .iter()
            .map(|rule| rule["target"].as_str().unwrap())
            .collect();
        let expected: &[_] = match case {
            "review-unqualified-view-drop" => &[
                "table:reader_view",
                "table:active_readers",
                "table:replacement_readers",
            ],
            "review-temp-alter" => &["table:readers", "table:cleaned_items"],
            _ => &["table:readers"],
        };
        assert_eq!(targets, expected, "{case}");
    }
}

#[test]
fn postgres_idempotent_guard_conditional_bindings_check_json_snapshot() {
    let root = idempotent_guard_fixture();
    let cases = [
        "final-index-drop",
        "final-index-fallback",
        "final-ordered-create",
        "final-partition-drop",
        "final-search-path-drop",
        "final-variable-guard",
        "final-view-drop-do",
        "final-view-rename",
        "final-view-replacement",
    ]
    .map(|case| (case, root.clone(), root.join(format!("{case}.yml"))));
    let result = check_cases("postgres_idempotent_guard_conditional_bindings", &cases);
    for (case, _, _) in cases {
        let target = match case {
            "final-index-fallback" => "table:entries",
            "final-search-path-drop" => "table:items",
            "final-view-drop-do" => "table:reader_view",
            "final-view-replacement" => "view:renamed_readers",
            _ => "table:readers",
        };
        let findings = result[case]["report"]["rules"]
            .as_array()
            .expect("rule findings");
        assert!(
            findings.iter().any(|finding| finding["target"] == target),
            "{case}: {result}"
        );
    }
}

#[test]
fn postgres_idempotent_guard_binding_regressions_check_json_snapshot() {
    let root = idempotent_guard_fixture();
    let cases = [
        "final-review-index-plain-column",
        "final-review-shared-line",
        "final-review-separate-lines",
        "final-review-view-drop",
    ]
    .map(|case| (case, root.clone(), root.join(format!("{case}.yml"))));
    let result = check_cases("postgres_idempotent_guard_binding_regressions", &cases);
    let shared = &result["final-review-shared-line"];
    let separate = &result["final-review-separate-lines"];
    assert_eq!(shared["report"]["rules"], separate["report"]["rules"]);
    assert_eq!(shared["report"]["warnings"], separate["report"]["warnings"]);
    assert_eq!(shared["exitCode"], 0);
    let view_drop = &result["final-review-view-drop"];
    assert_eq!(view_drop["exitCode"], 1);
    assert_eq!(
        view_drop["report"]["rules"][0]["target"],
        "table:reader_view"
    );
    let index_drop = &result["final-review-index-plain-column"];
    assert_eq!(index_drop["exitCode"], 1);
    assert_eq!(index_drop["report"]["rules"][0]["target"], "table:readers");
}

fn check_cases(name: &str, cases: &[(&str, PathBuf, PathBuf)]) -> serde_json::Value {
    super::check_json_snapshot::assert_saved_fixture_report(name, cases, &[], &[])
}
