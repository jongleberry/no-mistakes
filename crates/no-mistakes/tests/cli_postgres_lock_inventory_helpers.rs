use super::super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn executor_helper_args_check_json_snapshot() {
    let root = rules_path("postgres-lock-inventory", "fixture", "executor-helper-args");
    let cases = [(
        "executor-helper-args",
        root.clone(),
        root.join(".no-mistakes.yml"),
    )];
    let reports =
        assert_saved_fixture_report("postgres_lock_inventory_executor_helpers", &cases, &[], &[]);
    let findings = reports["executor-helper-args"]["report"]["rules"]
        .as_array()
        .unwrap();
    let pairs: Vec<_> = findings
        .iter()
        .map(|finding| {
            (
                finding["file"].as_str().unwrap(),
                finding["line"].as_u64().unwrap(),
                finding["target"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        pairs,
        [
            ("src/app.ts", 28, "advisory-lock"),
            ("src/app.ts", 47, "for-update"),
            ("src/app.ts", 49, "for-share"),
            ("src/app.ts", 50, "for-update"),
            ("src/app.ts", 51, "for-update"),
            ("src/app.ts", 55, "for-no-key-update"),
            ("src/app.ts", 71, "unanalyzable"),
            ("src/app.ts", 72, "unanalyzable"),
            ("src/app.ts", 73, "unanalyzable"),
            ("src/app.ts", 74, "unanalyzable"),
            ("src/app.ts", 75, "unanalyzable"),
            ("src/app.ts", 76, "unanalyzable"),
        ]
    );
}

#[test]
fn moving_unrelated_preflight_read_out_of_transaction_preserves_inventory_and_keys() {
    let inside = rules_path(
        "postgres-lock-inventory",
        "fixture",
        "executor-helper-preflight-inside",
    );
    let outside = rules_path(
        "postgres-lock-inventory",
        "fixture",
        "executor-helper-preflight-outside",
    );
    let before = run_inventory(&inside);
    let after = run_inventory(&outside);
    assert!(before.unanalyzed.is_empty(), "{:?}", before.unanalyzed);
    assert!(after.unanalyzed.is_empty(), "{:?}", after.unanalyzed);
    assert_eq!(before.counts, after.counts);
    assert_eq!(before.sites.len(), 1);
    let before_keys: Vec<_> = before
        .sites
        .iter()
        .map(|site| (&site.file, &site.category, &site.key))
        .collect();
    let after_keys: Vec<_> = after
        .sites
        .iter()
        .map(|site| (&site.file, &site.category, &site.key))
        .collect();
    assert_eq!(before_keys, after_keys);
}

#[test]
fn co_demand_with_lock_reason_and_written_rows_only_preserves_sibling_rule_findings() {
    let root = rules_path("postgres-lock-inventory", "fixture", "executor-helper-args");
    let run = |config: &str| {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["--lock-timeout", "0", "check", "--root"])
            .arg(&root)
            .args(["--config", config, "--format", "json"])
            .output()
            .unwrap();
        assert_ne!(
            output.status.code(),
            Some(2),
            "{config}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        report["rules"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|finding| finding["rule"] != "postgres-lock-inventory")
            .cloned()
            .collect::<Vec<_>>()
    };
    let without = run("without-inventory.yml");
    assert!(!without.is_empty());
    assert_eq!(without, run("co-demand-all-lock-rules.yml"));
}

#[test]
fn unmodeled_syntax_in_helpers_reports_unresolved() {
    let root = rules_path(
        "postgres-lock-inventory",
        "fixture",
        "executor-helper-unmodeled-syntax",
    );
    let report = run_inventory(&root);
    assert!(report.sites.is_empty(), "{:?}", report.sites);
    let lines: Vec<_> = report
        .unanalyzed
        .iter()
        .map(|entry| (entry.file.as_str(), entry.line))
        .collect();
    assert_eq!(
        lines,
        [
            ("src/app.ts", 41),
            ("src/app.ts", 42),
            ("src/app.ts", 43),
            ("src/app.ts", 44),
        ]
    );
}

#[test]
fn shadowed_sql_and_boolean_bindings_report_unresolved() {
    let root = rules_path(
        "postgres-lock-inventory",
        "fixture",
        "executor-helper-shadowing",
    );
    let report = run_inventory(&root);
    assert!(report.sites.is_empty(), "{:?}", report.sites);
    let lines: Vec<_> = report
        .unanalyzed
        .iter()
        .map(|entry| (entry.file.as_str(), entry.line))
        .collect();
    assert_eq!(
        lines,
        [
            ("src/app.ts", 67),
            ("src/app.ts", 68),
            ("src/app.ts", 69),
            ("src/app.ts", 70),
            ("src/app.ts", 71),
        ]
    );
}

#[test]
fn executor_option_properties_helpers_preserve_call_site_locks() {
    let root = rules_path(
        "postgres-lock-inventory",
        "fixture",
        "executor-helper-option-properties",
    );
    let report = run_inventory(&root);
    assert!(report.unanalyzed.is_empty(), "{:?}", report.unanalyzed);
    // A reviewed site's key must not shift when an excluded helper call also resolves.
    assert_eq!(
        report.sites.iter().find(|s| s.line == 34).unwrap().key,
        "fb1151539f87668a2082b07174077e2e#6"
    );
    let sites: Vec<_> = report
        .sites
        .iter()
        .map(|site| (site.file.as_str(), site.line, site.category.as_str()))
        .collect();
    assert_eq!(
        sites,
        [
            ("src/app.ts", 6, "for-update"),
            ("src/app.ts", 19, "for-update"),
            ("src/app.ts", 28, "for-update"),
            ("src/app.ts", 29, "for-update"),
            ("src/app.ts", 31, "for-update"),
            ("src/app.ts", 32, "for-update"),
            ("src/app.ts", 34, "for-update"),
            ("src/app.ts", 35, "for-update"),
        ]
    );
}

#[test]
fn destructured_and_unmodeled_parameter_patterns_never_drop_locks() {
    let root = rules_path(
        "postgres-lock-inventory",
        "fixture",
        "executor-helper-destructured",
    );
    let report = run_inventory(&root);
    let sites: Vec<_> = report
        .sites
        .iter()
        .map(|site| (site.file.as_str(), site.line, site.category.as_str()))
        .collect();
    assert_eq!(
        sites,
        [
            ("src/app.ts", 6, "for-update"),
            ("src/app.ts", 92, "for-update"),
            ("src/app.ts", 93, "for-update"),
            ("src/app.ts", 94, "for-update"),
            ("src/app.ts", 96, "for-update"),
            ("src/app.ts", 97, "for-update"),
        ]
    );
    let unanalyzed: Vec<_> = report
        .unanalyzed
        .iter()
        .map(|entry| (entry.file.as_str(), entry.line))
        .collect();
    assert_eq!(
        unanalyzed,
        [
            ("src/app.ts", 98),
            ("src/app.ts", 99),
            ("src/app.ts", 100),
            ("src/app.ts", 101),
            ("src/app.ts", 102),
        ]
    );
}

fn run_inventory(
    root: &std::path::Path,
) -> no_mistakes::postgres_lock_inventory::LockInventoryReport {
    run_config(root, ".no-mistakes.yml")
}

fn run_config(
    root: &std::path::Path,
    config: &str,
) -> no_mistakes::postgres_lock_inventory::LockInventoryReport {
    no_mistakes::postgres_lock_inventory::run(
        &no_mistakes::postgres_lock_inventory::PostgresLockInventoryOptions {
            root: root.to_path_buf(),
            config: Some(config.into()),
            write_baseline: false,
        },
    )
    .unwrap()
}

#[test]
fn recognized_helper_queries_keep_their_main_baseline() {
    let root = rules_path("postgres-lock-inventory", "fixture", "executor-helper-once");
    let report = run_inventory(&root);
    assert_eq!(
        report.sites.iter().map(|s| s.line).collect::<Vec<_>>(),
        [3, 6]
    );
    assert!(report.added.is_empty());
    assert!(report.removed.is_empty());
    assert!(report.unanalyzed.is_empty());
}

#[test]
fn only_queries_missing_from_the_scan_are_reported_per_caller() {
    let root = rules_path(
        "postgres-lock-inventory",
        "fixture",
        "executor-helper-scope",
    );
    for config in [".no-mistakes.yml", "project.yml"] {
        let report = run_config(&root, config);
        assert_eq!(
            report.sites.iter().map(|s| s.line).collect::<Vec<_>>(),
            [7, 17, 18, 19, 20]
        );
        assert_eq!(
            report.unanalyzed.iter().map(|s| s.line).collect::<Vec<_>>(),
            [13]
        );
    }
}

#[test]
fn opaque_members_and_options_report_only_transaction_arguments() {
    let root = rules_path(
        "postgres-lock-inventory",
        "fixture",
        "executor-helper-opaque",
    );
    let report = run_inventory(&root);
    assert!(report.sites.is_empty());
    assert_eq!(
        report.unanalyzed.iter().map(|s| s.line).collect::<Vec<_>>(),
        [9, 14, 19, 25, 48, 49, 50, 51, 58, 59]
    );
}

#[test]
fn namespace_and_options_read_twins_are_clean_and_rest_is_unknown() {
    let root = rules_path(
        "postgres-lock-inventory",
        "fixture",
        "executor-helper-aliases",
    );
    let report = run_inventory(&root);
    assert_eq!(
        report.sites.iter().map(|s| s.line).collect::<Vec<_>>(),
        [19, 21]
    );
    assert_eq!(
        report.unanalyzed.iter().map(|s| s.line).collect::<Vec<_>>(),
        [22]
    );
}

#[test]
fn proven_member_executors_do_not_add_helper_gaps() {
    let root = rules_path(
        "postgres-lock-inventory",
        "fixture",
        "executor-helper-members",
    );
    for config in [".no-mistakes.yml", "members.yml"] {
        let report = run_config(&root, config);
        assert_eq!(report.sites.len(), 1);
        assert_eq!(report.sites[0].line, 16);
        assert_eq!(report.sites[0].key, "fb1151539f87668a2082b07174077e2e#1");
        assert_eq!(
            report
                .unanalyzed
                .iter()
                .map(|gap| (gap.file.as_str(), gap.line))
                .collect::<Vec<_>>(),
            [("src/app.ts", 19), ("src/app.ts", 20), ("src/app.ts", 21)]
        );
    }
}

#[test]
fn options_keep_the_executor_through_forwarding_fallbacks_and_captures() {
    let root = rules_path(
        "postgres-lock-inventory",
        "fixture",
        "executor-helper-query-options",
    );
    for config in [".no-mistakes.yml", "explicit.yml"] {
        let report = run_config(&root, config);
        let locks: Vec<_> = report
            .sites
            .iter()
            .map(|s| (s.file.as_str(), s.line, s.category.as_str()))
            .collect();
        assert_eq!(
            locks,
            [
                ("src/app.ts", 10, "for-update"),
                ("src/helpers.ts", 35, "for-share"),
            ],
            "{config}"
        );
        let gaps: Vec<_> = report
            .unanalyzed
            .iter()
            .map(|g| (g.file.as_str(), g.line))
            .collect();
        assert_eq!(
            gaps,
            [
                ("src/app.ts", 12),
                ("src/app.ts", 28),
                ("src/helpers.ts", 31),
            ],
            "{config}"
        );
    }
}
