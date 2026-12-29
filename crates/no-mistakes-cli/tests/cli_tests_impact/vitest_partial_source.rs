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
                    && w["file"] == format!("{config}.config.ts")),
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
            .any(|warning| warning["type"] == "test-config-fallback" && warning["file"] == config),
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
