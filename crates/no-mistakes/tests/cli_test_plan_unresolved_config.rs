// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{run, stdout};
use no_mistakes::tests::TestPlan;
use std::path::PathBuf;
use std::process::Output;

fn plan(framework: &str, changed: &str, options: &[&str]) -> Output {
    plan_fixture("unresolved-config", framework, changed, options)
}

fn plan_fixture(fixture: &str, framework: &str, changed: &str, options: &[&str]) -> Output {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(fixture);
    let mut args = vec![
        "--jobs",
        "1",
        "tests",
        "plan",
        framework,
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        changed,
    ];
    args.extend_from_slice(options);
    run(&args)
}

#[test]
fn vitest_unresolved_config_warns_outside_json_by_default() {
    let output = plan("vitest", "unit/setup.ts", &["--format", "json"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let report: TestPlan = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(report.fallback_triggered);
    assert_eq!(report.selected_tests[0].test_file, "unit/example.test.ts");
    assert!(stderr.contains("Warning: vitest.config.ts:14:"), "{stderr}");
    assert!(stderr.contains("readSetupFiles()"), "{stderr}");
    assert!(stderr.contains("Use a literal array"), "{stderr}");
}

#[test]
fn vitest_unresolved_config_errors_from_yaml_and_cli_can_override() {
    let output = plan("vitest", "unit/setup.ts", &["--config", "strict.yml"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{stderr}");
    assert!(output.stdout.is_empty());
    assert!(stderr.contains("vitest.config.ts:14:"), "{stderr}");
    assert!(stderr.contains("readSetupFiles()"), "{stderr}");
    assert!(stderr.contains("Use a literal array"), "{stderr}");

    let output = plan(
        "vitest",
        "unit/setup.ts",
        &["--config", "strict.yml", "--unresolved-config", "warn"],
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert!(stderr.contains("Warning: vitest.config.ts:14:"), "{stderr}");
}

#[test]
fn vitest_unresolved_config_is_visible_in_explain() {
    let output = plan("vitest", "unit/setup.ts", &["--format", "explain"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    insta::assert_snapshot!("vitest_unresolved_config_explain", stdout(&output));
}

#[test]
fn playwright_unresolved_config_warns_and_errors_for_selected_project() {
    let output = plan(
        "playwright",
        "browser/example.spec.ts",
        &["--format", "json"],
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let report: TestPlan = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(report.fallback_triggered);
    assert_eq!(
        report.fallback_reason.as_deref(),
        Some("Playwright test matchers could not be resolved statically")
    );
    assert!(report
        .warnings
        .iter()
        .any(|warning| warning.r#type == "test-config-fallback"));
    assert!(
        stderr.contains("Warning: playwright.config.ts:9:"),
        "{stderr}"
    );
    assert!(stderr.contains("readMatchers()"), "{stderr}");

    let output = plan(
        "playwright",
        "browser/example.spec.ts",
        &["--unresolved-config", "error"],
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{stderr}");
    assert!(output.stdout.is_empty());
    assert!(stderr.contains("playwright.config.ts:9:"), "{stderr}");
    assert!(stderr.contains("readMatchers()"), "{stderr}");
    assert!(stderr.contains("Use literal string globs"), "{stderr}");

    let output = plan(
        "playwright",
        "safe/example.spec.ts",
        &["--unresolved-config", "error"],
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let report: TestPlan = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(!report.fallback_triggered);
    assert_eq!(report.selected_tests[0].test_file, "safe/example.spec.ts");
}

#[test]
fn playwright_unresolved_config_keeps_unnamed_projects_distinct() {
    let safe = plan_fixture(
        "playwright-unnamed-projects",
        "playwright",
        "static/example.spec.ts",
        &["--format", "json"],
    );
    assert!(
        safe.status.success(),
        "{}",
        String::from_utf8_lossy(&safe.stderr)
    );
    insta::assert_snapshot!("playwright_unnamed_project_strict_plan", stdout(&safe));

    let unresolved = plan_fixture(
        "playwright-unnamed-projects",
        "playwright",
        "dynamic/example.spec.ts",
        &["--format", "json"],
    );
    assert!(!unresolved.status.success());
    assert!(unresolved.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&unresolved.stderr);
    assert!(
        stderr.contains("Playwright `testMatch` expression `readMatchers()`"),
        "{stderr}"
    );
}

#[test]
fn playwright_coverage_warns_for_rootless_server() {
    let output = plan_fixture(
        "playwright-rootless-server",
        "playwright",
        "backend/service.ts",
        &["--format", "json"],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: TestPlan = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(report.warnings.iter().any(|warning| {
        warning.r#type == "playwright-backend-unreachable" && warning.file == "backend/service.ts"
    }));
    insta::assert_snapshot!("playwright_rootless_server_plan", stdout(&output));
}

#[test]
fn impacted_checks_inherits_unresolved_config_policy() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/unresolved-config");
    let root_str = root.to_str().unwrap();

    let warn = run(&[
        "--jobs",
        "1",
        "impacted-checks",
        "--root",
        root_str,
        "--changed-file",
        "unit/setup.ts",
        "--json",
    ]);
    assert!(
        warn.status.success(),
        "{}",
        String::from_utf8_lossy(&warn.stderr)
    );
    let report: serde_json::Value = serde_json::from_str(&stdout(&warn)).unwrap();
    assert_eq!(report["fallback_triggered"], true);
    assert!(report["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|warning| warning["type"] == "test-config-fallback"));

    let strict = run(&[
        "--jobs",
        "1",
        "impacted-checks",
        "--root",
        root_str,
        "--config",
        "strict.yml",
        "--changed-file",
        "unit/setup.ts",
        "--json",
    ]);
    let stderr = String::from_utf8_lossy(&strict.stderr);
    assert!(!strict.status.success(), "{stderr}");
    assert!(strict.stdout.is_empty());
    assert!(stderr.contains("vitest.config.ts:14:"), "{stderr}");
    assert!(stderr.contains("readSetupFiles()"), "{stderr}");

    let generic_only = run(&[
        "--jobs",
        "1",
        "impacted-checks",
        "--root",
        root_str,
        "--config",
        "strict.yml",
        "--changed-file",
        "unit/setup.ts",
        "--generic-only",
        "--json",
    ]);
    assert!(
        generic_only.status.success(),
        "{}",
        String::from_utf8_lossy(&generic_only.stderr)
    );
    let report: serde_json::Value = serde_json::from_str(&stdout(&generic_only)).unwrap();
    assert_eq!(report["fallback_triggered"], false);
}

#[test]
fn impacted_checks_describes_scoped_fallback_in_text_formats() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/unresolved-config");
    for (format, snapshot) in [
        ("human", "impacted_checks_scoped_fallback_human"),
        ("md", "impacted_checks_scoped_fallback_markdown"),
    ] {
        let output = run(&[
            "--jobs",
            "1",
            "impacted-checks",
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            "browser/example.spec.ts",
            "--format",
            format,
        ]);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let text = stdout(&output);
        assert!(
            text.ends_with("note: test selection fallback triggered\n"),
            "{text}"
        );
        insta::assert_snapshot!(snapshot, text);
    }
}

#[test]
fn impacted_checks_reports_ordinary_changes_under_strict_config() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/unresolved-config");
    let output = run(&[
        "--jobs",
        "1",
        "impacted-checks",
        "--root",
        root.to_str().unwrap(),
        "--config",
        "strict.yml",
        "--changed-file",
        "safe/example.spec.ts",
        "--json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(report["fallback_triggered"], false);
    let checks = report["checks"].as_array().unwrap();
    assert_eq!(checks.len(), 1);
    assert_eq!(
        checks[0]["files"],
        serde_json::json!(["safe/example.spec.ts"])
    );
    let warnings = report["warnings"].as_array().unwrap();
    assert!(!warnings
        .iter()
        .any(|warning| warning["type"] == "test-config-fallback"));
}
