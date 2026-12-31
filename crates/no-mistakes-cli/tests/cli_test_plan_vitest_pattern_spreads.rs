// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};
use std::process::Output;

fn run_plan(fixture_name: &str, changed: &str, extra: &[&str]) -> Output {
    let root = fixture(fixture_name);
    let mut args = vec![
        "tests",
        "plan",
        "vitest",
        "--root",
        root.to_str().unwrap(),
        "--environment",
        "pullRequest",
        "--changed-file",
        changed,
        "--format",
        "json",
    ];
    args.extend_from_slice(extra);
    run(&args)
}

fn plan(fixture_name: &str, changed: &str, reported: bool) -> Value {
    let output = run_plan(fixture_name, changed, &[]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(plan["fallback_triggered"], reported);
    plan
}

/// `reported` says whether the config changes a list after its value was read.
fn assert_project_cases(fixture_name: &str, reported: bool, cases: &[(&str, &str, &str)]) {
    for &(changed, expected_test, expected_project) in cases {
        let report = plan(fixture_name, changed, reported);
        assert_eq!(
            report["groups"][0]["selected"],
            json!([expected_test]),
            "{fixture_name} {changed}: {report:#}"
        );
        assert_eq!(
            target_projects(&report, expected_test),
            vec![expected_project.to_string()],
            "{fixture_name} {changed}: {report:#}"
        );
    }
}

fn target_projects(plan: &Value, test_file: &str) -> Vec<String> {
    let selected = plan["selected_tests"].as_array().unwrap();
    let entry = selected
        .iter()
        .find(|entry| entry["test_file"] == test_file)
        .unwrap_or_else(|| panic!("expected {test_file} in {plan:#}"));
    entry["targets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|target| target["project"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn vitest_resolves_local_and_imported_spreads_in_include_and_exclude() {
    assert_project_cases(
        "vitest-pattern-spreads",
        true,
        &[
            ("src/imported.ts", "tests/imported-spread.test.mts", "unit-no-data"),
            ("src/local.ts", "tests/local-spread.test.mts", "unit-no-data"),
            ("src/member.ts", "tests/member-spread.test.mts", "unit-no-data"),
            ("src/star.ts", "tests/star-spread.test.mts", "unit-no-data"),
            ("src/local-member.ts", "tests/local-member.test.mts", "unit-no-data"),
            ("src/single.ts", "tests/single.test.mts", "unit-single"),
            ("src/shadowed.ts", "tests/shadowed.test.mts", "unit-shadowed"),
            ("src/data.ts", "tests/data.test.mts", "unit-data"),
        ],
    );
}

#[test]
fn vitest_resolves_commonjs_require_spreads_in_include_and_exclude() {
    assert_project_cases(
        "vitest-pattern-spreads-cjs",
        false,
        &[
            ("src/cjs.ts", "tests/cjs-spread.test.mts", "unit-cjs"),
            ("src/cjs-member.ts", "tests/cjs-member.test.mts", "unit-cjs"),
            ("src/data.ts", "tests/data.test.mts", "unit-data"),
        ],
    );
}

#[test]
fn vitest_reports_invalid_include_pattern_configs() {
    let cases = [
        (
            "vitest-pattern-spreads-invalid-entry",
            "expected string literal array entries for include",
        ),
        (
            "vitest-pattern-spreads-invalid-type",
            "expected string literal or string array for include",
        ),
    ];
    for (fixture_name, expected_error) in cases {
        let output = run_plan(
            fixture_name,
            "tests/sample.test.mts",
            &["--unresolved-config", "error"],
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "{fixture_name}: {stderr}");
        assert!(stderr.contains(expected_error), "{fixture_name}: {stderr}");
    }
}

#[test]
fn vitest_keeps_literal_excludes_beside_an_unresolved_workspace_import() {
    let output = run_plan(
        "vitest-mixed-exclude",
        "apps/web/src/value.ts",
        &["--full-suite-threshold", "off"],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(report["fallback_triggered"], true);
    assert!(report["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|warning| {
            warning["type"] == "test-config-fallback"
                && warning["file"] == "apps/web/vite.config.mts"
                && warning["message"].as_str().unwrap().contains("exclude")
        }));
    // Filename fallback can still select the integration test outside the web project.
    let web = report["execution_targets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|target| target["cwd"] == "apps/web" && target["config"] == "vite.config.mts")
        .unwrap();
    assert_eq!(web["test_files"], json!(["src/value.test.ts"]));
}
