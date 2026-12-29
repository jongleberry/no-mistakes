//! Test, project, runner config and impact globs ignore a leading `./`.

use crate::saved_fixture;
use std::process::Command;

fn run(fixture: &str, args: &[&str]) -> String {
    let saved = saved_fixture::materialize("test-plan", "dot-slash-globs");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(args)
        .arg("--root")
        .arg(saved.path().join(fixture))
        .output()
        .expect("no-mistakes should run");
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

/// `included` is selected and `excluded`, which the configuration excludes, is not.
fn assert_selects(fixture: &str, config: &str, runner: &str, included: &str, excluded: &str) {
    let paths = run(
        fixture,
        &[
            "tests",
            "plan",
            "--full-suite-threshold=off",
            runner,
            "--config",
            config,
            "--changed-file",
            included,
            "--changed-file",
            excluded,
            "--format",
            "paths",
        ],
    );
    assert_eq!(paths.trim(), included, "{runner} with {config}");
}

#[test]
fn every_runner_project_map_accepts_a_leading_dot_slash() {
    let js = |runner: &str, suffix: &str| {
        (
            format!("{runner}/order.{suffix}.ts"),
            format!("{runner}/slow.{suffix}.ts"),
        )
    };
    let native = |directory: &str, extension: &str| {
        (
            format!("{directory}/OrderTests.{extension}"),
            format!("{directory}/SlowTests.{extension}"),
        )
    };
    for (runner, (included, excluded)) in [
        ("bun", js("bun", "test")),
        ("dotnet", native("dotnet/Unit", "cs")),
        ("jest", js("jest", "test")),
        ("node", js("node", "test")),
        ("playwright", js("playwright", "spec")),
        ("swift", native("swift/Tests", "swift")),
        ("vitest", js("vitest", "test")),
    ] {
        for config in [".no-mistakes.yml", "plain.yml"] {
            assert_selects("", config, runner, &included, &excluded);
        }
    }
}

#[test]
fn a_runner_config_accepts_a_leading_dot_slash() {
    let paths = run(
        "runner-config",
        &[
            "tests",
            "plan",
            "vitest",
            "--full-suite-threshold=off",
            "--changed-file",
            "src/order.check.ts",
            "--changed-file",
            "src/slow.check.ts",
            "--format",
            "paths",
        ],
    );
    assert_eq!(paths.trim(), "src/order.check.ts");
}

#[test]
fn a_project_setup_mock_applies_through_a_leading_dot_slash() {
    let report = run("mocks", &["check", "--format", "json"]);
    let report: serde_json::Value = serde_json::from_str(&report).unwrap();
    assert_eq!(report["rules"], serde_json::json!([]));
}

#[test]
fn a_rule_limited_to_a_project_reports_through_a_leading_dot_slash() {
    let saved = saved_fixture::materialize("test-plan", "dot-slash-globs");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--format", "json", "--root"])
        .arg(saved.path().join("rule"))
        .output()
        .expect("no-mistakes should run");
    assert_eq!(output.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let findings = report["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0]["file"], "src/loader.ts");
    assert_eq!(findings[0]["line"], 2);
}

#[test]
fn a_runner_config_path_glob_accepts_a_leading_dot_slash() {
    let changed = "packages/a/src/a.check.ts";
    let paths = run(
        "configs",
        &[
            "tests",
            "plan",
            "vitest",
            "--full-suite-threshold=off",
            "--changed-file",
            changed,
            "--format",
            "paths",
        ],
    );
    assert_eq!(paths.trim(), changed);

    let saved = saved_fixture::materialize("test-plan", "dot-slash-globs");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--format", "json", "--root"])
        .arg(saved.path().join("configs"))
        .output()
        .expect("no-mistakes should run");
    assert_eq!(output.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["rules"][0]["file"], "packages/a/src/loader.ts");
}

#[test]
fn a_swift_include_picks_its_package_through_a_leading_dot_slash() {
    let report = run(
        "swift-packages",
        &[
            "tests",
            "plan",
            "swift",
            "--changed-file",
            "clients/core-extra/Tests/ExtraTests/ExtraTests.swift",
            "--format",
            "json",
        ],
    );
    let report: serde_json::Value = serde_json::from_str(&report).unwrap();
    let packages: Vec<&str> = report["execution_targets"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|target| target["config"].as_str())
        .collect();
    assert!(!packages.is_empty(), "{report:#}");
    assert!(
        packages
            .iter()
            .all(|package| *package == "clients/core-extra"),
        "{report:#}"
    );
}

#[test]
fn a_test_plan_environment_accepts_a_leading_dot_slash() {
    assert_selects(
        "environment",
        ".no-mistakes.yml",
        "vitest",
        "tests/order.test.ts",
        "tests/slow.test.ts",
    );
}

fn playwright_plan(fixture: &str, changed: &str) -> String {
    let paths = run(
        fixture,
        &[
            "tests",
            "plan",
            "playwright",
            "--full-suite-threshold=off",
            "--changed-file",
            changed,
            "--format",
            "paths",
        ],
    );
    paths.trim().to_owned()
}

#[test]
fn a_changed_page_selects_the_spec_of_a_dot_slash_test_include() {
    assert_eq!(
        playwright_plan("navigation", "app/settings/page.tsx"),
        "tests/settings.spec.ts"
    );
}

#[test]
fn a_changed_component_selects_its_spec_through_a_dot_slash_selector_include() {
    assert_eq!(
        playwright_plan("selectors", "app/components/Save.tsx"),
        "tests/save.spec.ts"
    );
}

#[test]
fn a_playwright_config_pattern_with_a_dot_slash_ignores_nothing() {
    assert_eq!(
        playwright_plan("playwright-config", "e2e/slow.spec.ts"),
        "e2e/slow.spec.ts"
    );
}

#[test]
fn impact_globs_accept_a_leading_dot_slash() {
    let report = run(
        "impact",
        &["tests", "impact", "src/feature.ts", "--format", "json"],
    );
    let report: serde_json::Value = serde_json::from_str(&report).unwrap();
    assert_eq!(
        report["selected_tests"][0]["test_file"],
        "tests/feature.mock.test.ts"
    );
    assert!(report["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|warning| warning["type"] == "registry-hint"));
}
