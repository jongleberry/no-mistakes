use super::{run, stdout, PathBuf};
use serde_json::Value;

fn plan_for(config: &str, files: &[&str]) -> Value {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/vitest-partial-source");
    let mut args = vec![
        "tests",
        "plan",
        "vitest",
        "--root",
        root.to_str().unwrap(),
        "--config",
        config,
        "--format",
        "json",
        "--full-suite-threshold",
        "100",
    ];
    for &file in files {
        args.extend(["--changed-file", file]);
    }
    let output = run(&args);
    assert!(output.status.success(), "{config}: {output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn plan(config: &str) -> Value {
    plan_for(
        config,
        &[
            "ordinary.test.ts",
            "src/first.ts",
            "src/last.ts",
            "src/component.vue",
            "src/lossy.ts",
        ],
    )
}

fn selected(plan: &Value) -> Vec<&str> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect()
}

#[test]
fn computed_patterns_keep_the_readable_entries_and_warn() {
    for config in [
        "conditional",
        "call",
        "undefined",
        "mixed",
        "spread",
        "changed",
    ] {
        let report = plan(&format!("{config}.yml"));
        let files = selected(&report);
        assert!(files.contains(&"ordinary.test.ts"), "{config}: {report}");
        assert_eq!(report["fallback_triggered"], true, "{config}: {report}");
        assert!(
            report["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|w| w["type"] == "test-config-fallback"
                    && w["file"] == format!("{config}.config.ts")
                    && w["message"].as_str().unwrap().contains("includeSource")),
            "{report}"
        );
        if matches!(config, "mixed" | "spread" | "changed") {
            assert!(
                files.contains(&"src/first.ts") && files.contains(&"src/last.ts"),
                "{report}"
            );
        }
    }
}

#[test]
fn source_markers_survive_invalid_bytes_in_comments() {
    let report = plan("static.yml");
    let files = selected(&report);
    assert!(
        files.contains(&"src/lossy.ts") && files.contains(&"src/component.vue"),
        "{report}"
    );
    assert_incomplete(&report, "static.config.ts");
}

#[test]
fn unreadable_source_warns_without_losing_other_candidates() {
    let report = plan("skip.yml");
    assert!(selected(&report).contains(&"src/last.ts"), "{report}");
    assert!(
        report["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["type"] == "unreadable-source" && w["file"] == "src/first.ts"),
        "{report}"
    );
}

fn assert_incomplete(report: &Value, config: &str) {
    assert_eq!(report["fallback_triggered"], true, "{report}");
    assert!(
        report["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| warning["type"] == "test-config-fallback"
                && warning["file"] == config
                && warning["message"]
                    .as_str()
                    .unwrap()
                    .contains("includeSource")),
        "{report}"
    );
}

#[test]
fn vue_helper_change_warns_about_unindexed_imports() {
    let report = plan_for("vue.yml", &["src/helper.ts"]);
    assert_incomplete(&report, "vue.config.ts");
}

#[test]
fn unsupported_extglob_warns_instead_of_matching_nothing() {
    let report = plan_for("extglob.yml", &["src/helper.ts"]);
    assert_incomplete(&report, "extglob.config.ts");
}

#[test]
fn invalid_source_glob_does_not_discard_valid_patterns() {
    let report = plan_for("invalid.yml", &["src/helper.ts"]);
    assert_incomplete(&report, "invalid.config.ts");
    assert_eq!(selected(&report), ["src/consumer.ts"]);
}

#[test]
fn translated_optional_groups_and_excluded_vue_files_need_no_fallback() {
    let report = plan_for("control.yml", &["src/helper.ts"]);
    assert_eq!(selected(&report), ["src/consumer.ts"]);
    assert_eq!(report["fallback_triggered"], false, "{report}");
    assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
}

fn check(config: &str) -> (bool, Value) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/vitest-partial-source");
    let output = run(&[
        "check",
        "--root",
        root.to_str().unwrap(),
        "--config",
        &format!("{config}.yml"),
        "--format",
        "json",
    ]);
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    (output.status.success(), report)
}

#[test]
fn named_project_checks_still_see_in_source_imports() {
    let (success, report) = check("named");
    assert!(!success, "{report}");
    assert!(report.get("incomplete").is_none(), "{report}");
    for file in ["src/consumer.ts", "src/view.vue"] {
        assert!(
            report["rules"].as_array().unwrap().iter().any(|finding| {
                finding["file"] == file && finding["rule"] == "integration-test-no-mocks"
            }),
            "{report}"
        );
    }
}

#[test]
fn source_discovery_gaps_do_not_hide_vitest_projects() {
    for config in [
        "vue",
        "extglob",
        "invalid",
        "conditional",
        "mixed",
        "spread",
        "changed",
        "projects",
    ] {
        let (success, report) = check(config);
        assert!(
            report["incomplete"].is_null() || report["incomplete"] == serde_json::json!([]),
            "{config}: {report}"
        );
        assert!(success, "{config}: {report}");
    }
}

#[test]
fn workspace_json_selects_in_source_consumer() {
    let report = plan_for("workspace.yml", &["src/helper.ts"]);
    assert_eq!(selected(&report), ["src/consumer.ts"], "{report}");
    assert_eq!(report["fallback_triggered"], false, "{report}");
    assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
}

#[test]
fn projects_json_keeps_readable_patterns_and_warns() {
    let report = plan_for("projects.yml", &["src/helper.ts"]);
    assert_eq!(selected(&report), ["src/consumer.ts"], "{report}");
    assert_incomplete(&report, "vitest.projects.json");
}

#[test]
fn vitest_pattern_gaps_keep_selected_leaves_targeted_but_preserve_missing_evidence() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/vitest-pattern-gaps");
    for (key, changed, fallback) in [
        ("exclude", "ordinary.test.ts", false),
        ("exclude", "exclude.config.ts", true),
        ("includeSource", "ordinary.test.ts", false),
        ("includeSource", "helper.ts", true),
        ("includeSource", "extra.ts", true),
        ("include", "ordinary.test.ts", true),
    ] {
        let config = format!("{key}.yml");
        for mut args in [
            vec!["tests", "plan", "vitest", "--changed-file", changed],
            vec!["impacted-checks", changed],
        ] {
            args.extend([
                "--root",
                root.to_str().unwrap(),
                "--config",
                &config,
                "--format",
                "json",
            ]);
            let output = run(&args);
            assert!(output.status.success(), "{args:?}: {output:?}");
            let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
            assert_eq!(report["fallback_triggered"], fallback, "{args:?}: {report}");
            assert!(
                report["warnings"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|w| w["type"] == "test-config-fallback"
                        && w["file"] == format!("{key}.config.ts")),
                "{args:?}: {report}"
            );
            if !fallback {
                if args[0] == "tests" {
                    assert_eq!(selected(&report), [changed]);
                } else {
                    assert_eq!(report["checks"][0]["files"], serde_json::json!([changed]));
                }
            }
        }
    }
}

#[test]
fn unread_patterns_keep_fallback_for_unindexed_vitest_importers() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/vitest-unindexed");
    for config in ["computed.yml", "unsupported.yml", "partial.yml"] {
        let changed = "ordinary.test.ts";
        for mut args in [
            vec!["tests", "plan", "vitest", "--changed-file", changed],
            vec!["impacted-checks", changed],
        ] {
            args.extend([
                "--root",
                root.to_str().unwrap(),
                "--config",
                config,
                "--format",
                "json",
            ]);
            let output = run(&args);
            assert!(output.status.success(), "{args:?}: {output:?}");
            let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
            assert_eq!(report["fallback_triggered"], true, "{args:?}: {report}");
            assert!(report["warnings"].to_string().contains("includeSource"));
            if args[0] == "tests" {
                assert_eq!(selected(&report), [changed]);
            }
        }
    }
}

#[test]
fn unread_patterns_keep_fallback_for_unknown_and_non_utf8_markers() {
    for fixture in ["vitest-unindexed-unknown", "vitest-unindexed-non-utf8"] {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan")
            .join(fixture);
        let changed = "ordinary.test.ts";
        for mut args in [
            vec!["tests", "plan", "vitest", "--changed-file", changed],
            vec!["impacted-checks", changed],
        ] {
            args.extend([
                "--root",
                root.to_str().unwrap(),
                "--config",
                "computed.yml",
                "--format",
                "json",
            ]);
            let output = run(&args);
            assert!(output.status.success(), "{fixture} {args:?}: {output:?}");
            let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
            assert_eq!(
                report["fallback_triggered"], true,
                "{fixture} {args:?}: {report}"
            );
            assert!(report["warnings"].to_string().contains("includeSource"));
            if args[0] == "tests" {
                assert_eq!(selected(&report), [changed], "{fixture}: {report}");
            }
        }
    }
}

#[test]
fn unreadable_unindexed_source_still_warns_during_fallback_scan() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/vitest-unindexed-unknown");
    let output = run(&[
        "tests",
        "plan",
        "vitest",
        "--root",
        root.to_str().unwrap(),
        "--config",
        "skip.yml",
        "--changed-file",
        "ordinary.test.ts",
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(
        report["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["type"] == "unreadable-source" && w["file"] == "consumer.custom"),
        "{report}"
    );
}
