// no-mistakes-disable-file test-correspondence: CLI subprocess tests exercise the compiled planner
use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};
use std::path::PathBuf;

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

fn graph_root(case: &str) -> PathBuf {
    fixture("playwright-use-factories")
        .parent()
        .unwrap()
        .join("graph")
        .join(case)
}

fn dependents(case: &str, file: &str) -> Value {
    let root = graph_root(case);
    let output = run(&[
        "dependents",
        "--root",
        root.to_str().unwrap(),
        file,
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{case} {file}: {output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn graph_plan(case: &str, changed: &str) -> Value {
    let root = graph_root(case);
    let output = run(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        changed,
        "--full-suite-threshold",
        "off",
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{case} {changed}: {output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn assert_plan_row(result: &Value, spec: &str, confidence: &str, via: &str) {
    let tests = result["selected_tests"].as_array().unwrap();
    let row = tests
        .iter()
        .find(|row| row["test_file"] == spec)
        .unwrap_or_else(|| panic!("missing {spec} in {result}"));
    assert_eq!(row["confidence"], confidence, "{result}");
    assert_eq!(row["reasons"][0]["via"], json!([via]), "{result}");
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

#[test]
fn use_factories_unconditional_literal_matches_direct_literal_graph() {
    let literal = dependents("literal", "session.data");
    let files = literal["files"].as_array().unwrap();
    assert!(!files.is_empty(), "{literal}");
    assert!(
        files
            .iter()
            .any(|row| row["path"] == "e2e/one.spec.ts" && row["via"] == json!(["resource"])),
        "{literal}"
    );
    for case in ["factory", "spread-literal"] {
        let actual = dependents(case, "session.data");
        assert_eq!(actual["files"], literal["files"], "{case}: {actual}");
        let unrelated = graph_plan(case, "api/schema.json");
        assert_eq!(unrelated["warnings"], json!([]), "{case}: {unrelated}");
        assert_eq!(unrelated["fallback_triggered"], false, "{case}: {unrelated}");
        assert_eq!(unrelated["selected_tests"], json!([]), "{case}: {unrelated}");
    }
    let scope = plan("scope.yml", "session.data");
    assert_eq!(scope["warnings"], json!([]), "{scope}");
    assert_eq!(scope["fallback_triggered"], false, "{scope}");
    assert_eq!(scope["selected_tests"].as_array().unwrap().len(), 4, "{scope}");
    for spec in [
        "e2e/one.spec.ts",
        "e2e/two.spec.ts",
        "e2e/three.spec.ts",
        "e2e/four.spec.ts",
    ] {
        assert_plan_row(&scope, spec, "high", "playwright-storage-state");
    }
    let scope_unrelated = plan("scope.yml", "api/schema.json");
    assert_eq!(scope_unrelated["warnings"], json!([]), "{scope_unrelated}");
    assert_eq!(
        scope_unrelated["fallback_triggered"], false,
        "{scope_unrelated}"
    );
    assert_eq!(
        scope_unrelated["selected_tests"],
        json!([]),
        "{scope_unrelated}"
    );
}

#[test]
fn use_factories_conditional_call_stays_uncertain() {
    let graph = dependents("conditional-call", "session.data");
    assert_eq!(graph["files"], json!([]), "{graph}");
    let planned = graph_plan("conditional-call", "session.data");
    assert_plan_row(&planned, "e2e/one.spec.ts", "low", "playwright-storage-state");
}

#[test]
fn use_factories_different_paths_stay_uncertain() {
    for file in ["auth.json", "other.json"] {
        let graph = dependents("different-paths", file);
        assert_eq!(graph["files"], json!([]), "{file}: {graph}");
        let planned = graph_plan("different-paths", file);
        assert_plan_row(&planned, "e2e/one.spec.ts", "low", "playwright-storage-state");
    }
}

#[test]
fn use_factories_spread_after_property_stays_uncertain() {
    let graph = dependents("spread-after", "session.data");
    assert_eq!(graph["files"], json!([]), "{graph}");
    let planned = graph_plan("spread-after", "session.data");
    assert_plan_row(&planned, "e2e/one.spec.ts", "low", "playwright-storage-state");

    let inside = dependents("spread-inside", "session.data");
    assert_eq!(inside["files"], json!([]), "{inside}");
}

#[test]
fn use_factories_early_return_without_storage_state_stays_uncertain() {
    for case in ["early-return", "fallthrough"] {
        let graph = dependents(case, "session.data");
        assert_eq!(graph["files"], json!([]), "{case}: {graph}");
        let planned = graph_plan(case, "session.data");
        assert_plan_row(&planned, "e2e/one.spec.ts", "low", "playwright-storage-state");
    }
}

#[test]
fn use_factories_unreadable_return_stays_uncertain() {
    let graph = dependents("unreadable", "session.data");
    assert_eq!(graph["files"], json!([]), "{graph}");
    let planned = graph_plan("unreadable", "session.data");
    assert_plan_row(&planned, "e2e/one.spec.ts", "low", "playwright-storage-state");
}

#[test]
fn use_factories_async_and_generator_stay_uncertain() {
    for case in [
        "async-declaration",
        "generator-declaration",
        "async-expression",
        "generator-expression",
        "async-arrow",
        "imported-async",
        "imported-generator",
    ] {
        let graph = dependents(case, "session.data");
        assert_eq!(graph["files"], json!([]), "{case}: {graph}");
        let planned = graph_plan(case, "session.data");
        assert_eq!(planned["warnings"], json!([]), "{case}: {planned}");
        assert_eq!(planned["fallback_triggered"], false, "{case}: {planned}");
        assert_plan_row(&planned, "e2e/one.spec.ts", "low", "playwright-storage-state");
    }
}
