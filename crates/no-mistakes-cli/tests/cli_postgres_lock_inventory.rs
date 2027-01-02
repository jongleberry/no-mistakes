use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};
use no_mistakes::config::v2::{load_v2_config, Effort};
#[path = "cli_postgres_lock_inventory_after_helper.rs"]
mod after_helper;
#[path = "cli_postgres_lock_inventory_catalog.rs"]
mod catalog;
#[path = "cli_postgres_lock_inventory_fragment_forms.rs"]
mod fragment_forms;
#[path = "cli_postgres_lock_inventory_fragments.rs"]
mod fragments;
#[path = "common/git_tracked_rule.rs"]
mod git_tracked_rule;
#[path = "cli_postgres_lock_inventory_helpers.rs"]
mod helpers;

#[test]
fn postgres_lock_inventory_tracked_default_baseline_check_json_snapshot() {
    let fixture = git_tracked_rule::materialize_rule("postgres-lock-inventory", "default-baseline");
    let root = fixture.path();
    let cases = [
        ("tracked", root.to_path_buf(), Default::default()),
        (
            "null-effort",
            root.to_path_buf(),
            root.join("null-effort.yml"),
        ),
        (
            "empty-effort",
            root.to_path_buf(),
            root.join("empty-effort.yml"),
        ),
    ];
    let reports =
        assert_saved_fixture_report("postgres_lock_inventory_default_baseline", &cases, &[], &[]);
    assert_eq!(reports["tracked"]["exitCode"], 0);
    assert_eq!(reports["tracked"]["report"]["rules"], serde_json::json!([]));
    for (label, _, config_path) in &cases[1..] {
        assert_eq!(reports[*label], reports["tracked"]);
        let mut config = load_v2_config(root, Some(config_path)).unwrap();
        config.effort = Some(Effort::Low);
        let requested = config.requested_rule_analysis(&config.rules[0]).unwrap();
        assert_eq!(requested.effort, Effort::Low);
    }
}

#[test]
fn postgres_lock_inventory_check_json_snapshot() {
    let mut cases = [
        "added",
        "clean",
        "unknown",
        "gap-multiplicity",
        "moved",
        "removed",
        "suppressed",
        "helper-only",
        "routine",
        "recovered-advisory",
        "invalid-baseline",
        "imported-helper",
        "imported-alternatives",
        "callbacks",
        "registration",
        "constant-text-choices",
    ]
    .map(|name| {
        let root = rules_path("postgres-lock-inventory", "fixture", name);
        (name, root.clone(), root.join(".no-mistakes.yml"))
    })
    .to_vec();
    let root = rules_path("postgres-lock-inventory", "fixture", "gap-multiplicity");
    cases.push(("effort-max", root.clone(), root.join("effort.yml")));
    let suppression = rules_path("postgres-lock-inventory", "fixture", "disable-directives");
    let config = rules_path("postgres-lock-inventory", "fixture", "added").join(".no-mistakes.yml");
    cases.push(("disable-directives", suppression, config));
    let reports = assert_saved_fixture_report("postgres_lock_inventory", &cases, &[], &[]);
    assert_eq!(reports["added"]["exitCode"], 1);
    assert_eq!(
        reports["helper-only"]["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(reports["clean"]["exitCode"], 0);
    assert_eq!(reports["unknown"]["exitCode"], 1);
    assert_eq!(
        reports["gap-multiplicity"]["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        7
    );
    assert_eq!(reports["effort-max"], reports["gap-multiplicity"]);
    let routine = reports["routine"]["report"]["rules"].as_array().unwrap();
    assert_eq!(routine.len(), 4);
    let invalid = reports["invalid-baseline"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(invalid.len(), 2);
    assert!(invalid.iter().any(|finding| {
        finding["file"] == "baseline.json" && finding["target"] == "invalid-baseline"
    }));
    assert!(invalid
        .iter()
        .any(|finding| finding["rule"] == "postgres-no-offset"));
    assert_eq!(
        reports["imported-helper"]["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(reports["imported-helper"]["report"]["rules"][0]["line"], 8);
    assert!(reports["imported-helper"]["report"]["advisories"]
        .as_array()
        .unwrap()
        .is_empty());
    let alternatives = reports["imported-alternatives"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(alternatives.len(), 2);
    assert!(alternatives.iter().all(|finding| finding["line"] == 5));
    let callbacks = reports["callbacks"]["report"]["rules"].as_array().unwrap();
    assert_eq!(callbacks.len(), 3);
    assert!(callbacks
        .iter()
        .any(|finding| finding["line"] == 5 && finding["target"] == "for-update"));
    // Line 11 replaces the callback's own query method, which is a gap too.
    for line in [11, 12] {
        assert!(callbacks
            .iter()
            .any(|finding| finding["line"] == line && finding["target"] == "unanalyzable"));
    }
    assert_eq!(reports["suppressed"]["exitCode"], 0);
    assert_eq!(reports["moved"]["exitCode"], 0);
    assert_eq!(reports["removed"]["exitCode"], 1);
}

#[test]
fn inventory_invalid_effort_names_rule_and_allowed_values() {
    let root = rules_path("postgres-lock-inventory", "fixture", "gap-multiplicity");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--lock-timeout", "0", "check", "--root"])
        .arg(&root)
        .args(["--config", "invalid-effort.yml", "--format", "json"])
        .args(["--effort", "max"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let message = String::from_utf8(output.stderr).unwrap();
    assert!(
        message.contains("postgres-lock-inventory: invalid options.effort"),
        "{message}"
    );
    assert!(
        message.contains("low") && message.contains("max"),
        "{message}"
    );
}

#[test]
fn inventory_preserves_distinct_gaps_and_rejects_unsupported_analysis_options() {
    let root = rules_path("postgres-lock-inventory", "fixture", "gap-multiplicity");
    let report = no_mistakes::postgres_lock_inventory::run(
        &no_mistakes::postgres_lock_inventory::PostgresLockInventoryOptions {
            root: root.clone(),
            config: Some(".no-mistakes.yml".into()),
            write_baseline: false,
        },
    )
    .unwrap();
    let gaps: Vec<_> = report
        .unanalyzed
        .iter()
        .map(|gap| (gap.file.as_str(), gap.line, gap.reason.as_str()))
        .collect();
    assert_eq!(
        gaps,
        [
            ("app.ts", 3, "executor SQL could not be resolved"),
            ("app.ts", 3, "executor SQL could not be resolved"),
            ("app.ts", 7, "SQL could not be parsed completely"),
            ("imported.ts", 5, "SQL could not be parsed completely"),
            ("imported.ts", 5, "SQL could not be parsed completely"),
            ("locks.sql", 1, "SQL could not be parsed completely"),
            ("locks.sql", 1, "SQL could not be parsed completely"),
        ]
    );
    for (config, key) in [
        ("legacy-policy.yml", "unanalyzableSql"),
        ("shared-policy.yml", "unanalyzable"),
    ] {
        let error =
            no_mistakes::config::v2::load_v2_config(&root, Some(&root.join(config))).unwrap_err();
        assert!(
            error
                .to_string()
                .contains(&format!("does not support options.{key}")),
            "{error:#}"
        );
    }
}

#[test]
fn inventory_preserves_existing_rule_locations_check_json_snapshot() {
    let root = rules_path("postgres-lock-inventory", "fixture", "imported-helper");
    let cases = [
        (
            "without_inventory",
            root.clone(),
            root.join("no-offset.yml"),
        ),
        ("with_inventory", root.clone(), root.join("co-demand.yml")),
    ];
    let reports =
        assert_saved_fixture_report("postgres_lock_inventory_shared_locations", &cases, &[], &[]);
    let existing = |name: &str| {
        reports[name]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|finding| finding["rule"] == "postgres-no-offset")
            .cloned()
            .collect::<Vec<_>>()
    };
    let before = existing("without_inventory");
    assert!(!before.is_empty());
    assert_eq!(before, existing("with_inventory"));
}

#[test]
fn postgres_lock_inventory_baseline_unanalyzed_check_json_snapshot() {
    let base = rules_path("postgres-lock-inventory", "fixture", "baseline-unanalyzed");
    let mut cases = [
        "clean",
        "unanalyzed-grew",
        "resolved-added",
        "shrunk",
        "shrunk-unanalyzed-only",
        "repaired-query",
        "grew-and-removed",
        "legacy-suppressed-first",
        "mixed-legacy-growth",
        "reclassified-site",
        "grown-site",
        "failed-scan-with-growth",
        "failed-native-scan",
        "shrunk-site",
        "fingerprint-moved",
        "fingerprint-shrunk",
        "fingerprint-swapped",
    ]
    .map(|name| {
        let root = base.join(name);
        (name, root.clone(), root.join(".no-mistakes.yml"))
    })
    .to_vec();
    let reclassified = base.join("reclassified-site");
    cases.push((
        "legacy-reclassified-site",
        reclassified.clone(),
        reclassified.join("legacy.yml"),
    ));
    let parity = base.join("default-off-parity");
    cases.push((
        "default-omitted",
        parity.clone(),
        parity.join("default-omitted.yml"),
    ));
    cases.push((
        "default-false",
        parity.clone(),
        parity.join("default-false.yml"),
    ));
    let reports = assert_saved_fixture_report(
        "postgres_lock_inventory_baseline_unanalyzed",
        &cases,
        &[],
        &[],
    );
    assert_eq!(reports["clean"]["exitCode"], 0);
    assert_eq!(reports["clean"]["report"]["rules"], serde_json::json!([]));
    assert_eq!(reports["unanalyzed-grew"]["exitCode"], 1);
    assert_eq!(reports["resolved-added"]["exitCode"], 1);
    assert_eq!(reports["shrunk"]["exitCode"], 1);
    assert_eq!(reports["shrunk-unanalyzed-only"]["exitCode"], 1);
    assert_eq!(
        reports["legacy-suppressed-first"]["report"]["rules"][0]["line"],
        6
    );
    assert_eq!(reports["mixed-legacy-growth"]["exitCode"], 1);
    assert_eq!(reports["reclassified-site"]["exitCode"], 0);
    assert_eq!(reports["legacy-reclassified-site"]["exitCode"], 0);
    assert_eq!(reports["grown-site"]["exitCode"], 1);
    let growth = &reports["failed-scan-with-growth"]["report"]["rules"];
    assert_eq!(growth.as_array().unwrap().len(), 1);
    assert_eq!(growth[0]["line"], 7);
    let failed_scan = &reports["failed-native-scan"]["report"]["rules"];
    assert_eq!(failed_scan.as_array().unwrap().len(), 1);
    assert_eq!(failed_scan[0]["line"], 6);
    assert_eq!(reports["shrunk-site"]["exitCode"], 1);
    assert_eq!(reports["fingerprint-moved"]["exitCode"], 0);
    assert_eq!(reports["fingerprint-shrunk"]["exitCode"], 1);
    assert_eq!(reports["fingerprint-swapped"]["exitCode"], 1);
    assert_eq!(reports["grew-and-removed"]["exitCode"], 1);
    assert_eq!(reports["default-false"], reports["default-omitted"]);
}

#[test]
fn postgres_lock_inventory_reason_marker_snapshot_and_validation() {
    let root = rules_path("postgres-lock-inventory", "fixture", "reason-marker");
    let cases = [("reason-marker", root.clone(), root.join(".no-mistakes.yml"))];
    let reports =
        assert_saved_fixture_report("postgres_lock_inventory_reason_marker", &cases, &[], &[]);
    assert_eq!(reports["reason-marker"]["exitCode"], 1);
    let mut rules: Vec<_> = reports["reason-marker"]["report"]["rules"]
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
    rules.sort_unstable();
    assert_eq!(
        rules,
        [
            ("locks.sql", 7, "missing-reason-comment"),
            ("locks.sql", 10, "missing-reason-comment"),
            ("src/query.ts", 13, "missing-reason-comment"),
            ("src/query.ts", 17, "missing-reason-comment"),
        ]
    );

    let inventory = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "--lock-timeout",
            "0",
            "postgres",
            "lock-inventory",
            "--root",
        ])
        .arg(&root)
        .output()
        .unwrap();
    assert_eq!(inventory.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&inventory.stdout).unwrap();
    let mut unmarked: Vec<_> = report["unmarked"]
        .as_array()
        .unwrap()
        .iter()
        .map(|site| {
            (
                site["file"].as_str().unwrap(),
                site["line"].as_u64().unwrap(),
                site["category"].as_str().unwrap(),
            )
        })
        .collect();
    unmarked.sort_unstable();
    assert_eq!(
        unmarked,
        [
            ("locks.sql", 7, "for-update"),
            ("locks.sql", 10, "for-share"),
            ("src/query.ts", 13, "helper"),
            ("src/query.ts", 17, "for-update"),
            ("src/query.ts", 25, "for-update"),
            ("src/suppressed.ts", 4, "for-update"),
        ]
    );

    for (config, needle) in [
        (
            "window-without-marker.yml",
            "reasonCommentWindow requires requireReasonComment",
        ),
        (
            "multiline-marker.yml",
            "requireReasonComment must be a nonempty single-line marker",
        ),
    ] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["--lock-timeout", "0", "check", "--root"])
            .arg(&root)
            .arg("--config")
            .arg(root.join(config))
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{config}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(needle), "{config}: {stderr}");
    }

    let temp = git_tracked_rule::materialize_tracked(&root);
    let written = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "--lock-timeout",
            "0",
            "postgres",
            "lock-inventory",
            "--root",
        ])
        .arg(temp.path())
        .arg("--write-baseline")
        .output()
        .unwrap();
    assert_eq!(
        written.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&written.stderr)
    );
    let written_report: serde_json::Value = serde_json::from_slice(&written.stdout).unwrap();
    assert_eq!(written_report["baselineUpdated"], true);
    assert_eq!(written_report["unmarked"].as_array().unwrap().len(), 6);
}

#[test]
fn migration_locks_check_json_snapshot() {
    let root = rules_path("postgres-lock-inventory", "fixture", "migrations");
    let cases = [("migration", root.clone(), root.join(".no-mistakes.yml"))];
    let reports =
        assert_saved_fixture_report("postgres_lock_inventory_migrations", &cases, &[], &[]);
    let rules = reports["migration"]["report"]["rules"].as_array().unwrap();
    let missing: Vec<_> = rules
        .iter()
        .filter(|finding| finding["rule"] == "postgres-lock-reason")
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect();
    assert_eq!(missing, [16]);
}

#[test]
fn migration_catalog_baselines_only_unresolved_inputs_and_keeps_static_locks() {
    let fixture = super::saved_fixture::materialize_path(&rules_path(
        "postgres-lock-inventory",
        "fixture",
        "migrations",
    ));
    let report = write_catalog(fixture.path());
    assert_eq!(
        report["counts"],
        serde_json::json!({
            "for-update": 1, "for-no-key-update": 1, "for-share": 1, "for-key-share": 1
        }),
        "{report}"
    );
    assert_eq!(
        report["unanalyzed"].as_array().unwrap().len(),
        3,
        "{report}"
    );
    let path = fixture.path().join("catalog.json");
    let baseline = std::fs::read(&path).unwrap();
    write_catalog(fixture.path());
    assert_eq!(baseline, std::fs::read(path).unwrap());
}

#[test]
fn function_loop_gap_keeps_the_following_statement() {
    let fixture = super::saved_fixture::materialize("postgres-lock-inventory", "function-loop");
    let report = write_catalog(fixture.path());
    assert_eq!(report["unanalyzed"][0]["line"], 1);
    assert_eq!(report["sites"][0]["line"], 11);
    assert_eq!(report["sites"][0]["category"], "for-key-share");
}

fn write_catalog(root: &std::path::Path) -> serde_json::Value {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["postgres", "lock-inventory", "--root"])
        .arg(root)
        .args([
            "--config",
            ".no-mistakes.yml",
            "--write-baseline",
            "--lock-timeout",
            "0",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}
