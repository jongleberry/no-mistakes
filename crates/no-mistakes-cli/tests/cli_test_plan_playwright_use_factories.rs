// no-mistakes-disable-file test-correspondence: CLI subprocess tests exercise the compiled planner
use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

fn plan(config: &str, changed: &str) -> Value {
    let root = fixture("playwright-use-factories");
    let output = run(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root.to_str().unwrap(),
        "--config",
        config,
        "--changed-file",
        changed,
        "--full-suite-threshold",
        "off",
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{config}: {output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

#[test]
fn use_factories_inline_state_needs_no_file() {
    for config in [
        "declaration.yml",
        "expression.yml",
        "block.yml",
        "multiple.yml",
        "spread.yml",
        "project.yml",
        "imported.yml",
        "default.yml",
        "arrow.yml",
        "bound.yml",
        "declared.yml",
        "project_spread.yml",
    ] {
        let result = plan(config, "api/schema.json");
        assert_eq!(result["warnings"], json!([]), "{config}: {result}");
        assert_eq!(result["fallback_triggered"], false, "{config}: {result}");
        assert_eq!(result["selected_tests"], json!([]), "{config}: {result}");
    }
}

#[test]
fn use_factories_keep_paths_from_every_return() {
    for changed in ["api/schema.json", "auth.json", "other.json"] {
        let result = plan("paths.yml", changed);
        assert_eq!(result["warnings"], json!([]), "{result}");
        assert_eq!(result["fallback_triggered"], false, "{result}");
        let count = if changed == "api/schema.json" { 0 } else { 4 };
        assert_eq!(
            result["selected_tests"].as_array().unwrap().len(),
            count,
            "{result}"
        );
    }
}

#[test]
fn use_factories_unreadable_return_falls_back_only_for_state_files() {
    let known = plan("unknown.yml", "session.data");
    assert_eq!(
        known["selected_tests"].as_array().unwrap().len(),
        4,
        "{known}"
    );
    for (changed, fallback) in [("state.json", true), ("api/schema.json", false)] {
        let result = plan("unknown.yml", changed);
        assert_eq!(result["fallback_triggered"], fallback, "{result}");
        assert!(
            result["warnings"].to_string().contains("storageState"),
            "{result}"
        );
    }
}

#[test]
fn use_factories_module_call_ignores_project_shadow() {
    let result = plan("scope.yml", "session.data");
    assert_eq!(result["warnings"], json!([]), "{result}");
    assert_eq!(
        result["selected_tests"].as_array().unwrap().len(),
        4,
        "{result}"
    );
}
