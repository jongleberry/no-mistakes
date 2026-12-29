use super::{run, stdout, PathBuf};
use serde_json::Value;

fn plan(config: &str) -> Value {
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
    for file in [
        "ordinary.test.ts",
        "src/first.ts",
        "src/last.ts",
        "src/component.vue",
        "src/lossy.ts",
    ] {
        args.extend(["--changed-file", file]);
    }
    let output = run(&args);
    assert!(output.status.success(), "{config}: {output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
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
    assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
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
