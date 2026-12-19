// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{run, stdout};
use no_mistakes::tests::TestPlan;
use std::path::PathBuf;
use std::process::{Command, Output};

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
fn generic_plan_checks_only_unresolved_setup_candidates_inside_include_glob() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/unresolved-config");
    let args = [
        "--jobs",
        "1",
        "tests",
        "plan",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "unit/setup.ts",
        "--changed-file",
        "safe/example.spec.ts",
        "--unresolved-config",
        "error",
        "--json",
        "--include-glob",
    ];
    let filtered = run(&[args.as_slice(), &["safe/**"]].concat());
    let stderr = String::from_utf8_lossy(&filtered.stderr);
    assert!(filtered.status.success(), "{stderr}");
    let report: TestPlan = serde_json::from_str(&stdout(&filtered)).unwrap();
    assert_eq!(report.selected_tests.len(), 1);
    assert_eq!(report.selected_tests[0].test_file, "safe/example.spec.ts");
    let json: serde_json::Value = serde_json::from_slice(&filtered.stdout).unwrap();
    insta::assert_snapshot!(
        "vitest_unresolved_config_generic_filtered",
        serde_json::to_string_pretty(&json).unwrap()
    );

    let included = run(&[args.as_slice(), &["unit/**"]].concat());
    let stderr = String::from_utf8_lossy(&included.stderr);
    assert!(!included.status.success(), "{stderr}");
    assert!(included.stdout.is_empty());
    assert!(stderr.contains("readSetupFiles()"), "{stderr}");
}

#[test]
fn vitest_lockfile_full_suite_fallback_keeps_unresolved_setup_diagnostic() {
    let fixture = crate::saved_fixture::materialize("test-plan", "unresolved-config");
    let root = fixture.path().to_str().unwrap();
    let lockfiles = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/tests-plan-lockfile/framework-plan-lockfile-untraceable");
    let lockfile = fixture.path().join("pnpm-lock.yaml");
    std::fs::copy(lockfiles.join("initial/pnpm-lock.yaml"), &lockfile).unwrap();
    for args in [
        &["init", "-b", "main"][..],
        &["add", "pnpm-lock.yaml"],
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-m",
            "baseline",
        ],
    ] {
        let output = Command::new("git")
            .args(["-C", root])
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    std::fs::copy(lockfiles.join("after-pnpm-lock.yaml"), &lockfile).unwrap();

    let args = [
        "--jobs",
        "1",
        "tests",
        "plan",
        "vitest",
        "--root",
        root,
        "--changed-file",
        "unit/setup.ts",
        "--changed-file",
        "pnpm-lock.yaml",
        "--base",
        "HEAD",
        "--global-config-fallback=true",
        "--format",
        "explain",
        "--unresolved-config",
    ];
    for config in [&[][..], &["--config", "direct-only.yml"][..]] {
        let warn = run(&[args.as_slice(), &["warn"], config].concat());
        let stderr = String::from_utf8_lossy(&warn.stderr);
        assert!(warn.status.success(), "{stderr}");
        let report = stdout(&warn);
        assert!(
            report.contains("falling back to full test suite"),
            "{report}"
        );
        assert!(stderr.contains("Warning: vitest.config.ts:14:"), "{stderr}");
        insta::assert_snapshot!("vitest_unresolved_config_lockfile_fallback", report);

        let strict = run(&[args.as_slice(), &["error"], config].concat());
        let stderr = String::from_utf8_lossy(&strict.stderr);
        assert!(!strict.status.success(), "{stderr}");
        assert!(strict.stdout.is_empty());
        assert!(stderr.contains("readSetupFiles()"), "{stderr}");
    }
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
        let (_, after_note) = text
            .split_once("note: test selection fallback triggered\n")
            .unwrap_or_else(|| panic!("{text}"));
        assert!(
            after_note
                .lines()
                .all(|line| line.contains("Rules skill for these changes: ")),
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

#[test]
fn fallback_only_project_obeys_matcher_policy() {
    let run_plan = |policy| {
        plan(
            "playwright",
            "missing.asset",
            &[
                "--config",
                "direct-only.yml",
                "--environment",
                "ci",
                "--unresolved-config",
                policy,
                "--format",
                "json",
            ],
        )
    };
    let warn = run_plan("warn");
    assert!(warn.status.success());
    let report: TestPlan = serde_json::from_str(&stdout(&warn)).unwrap();
    assert_eq!(report.unaccounted_changed_files, ["missing.asset"]);
    assert!(report
        .warnings
        .iter()
        .any(|warning| warning.message.contains("readMatchers()")));
    let reason = report.fallback_reason.unwrap();
    assert!(reason.contains("missing.asset") && reason.contains("Playwright test matchers"));

    let strict = run_plan("error");
    assert!(!strict.status.success());
    assert!(strict.stdout.is_empty());
    assert!(String::from_utf8_lossy(&strict.stderr).contains("readMatchers()"));
}

#[test]
fn manual_alias_preserves_inventory_without_widening() {
    let output = plan_fixture(
        "unaccounted-alias",
        "vitest",
        "alias.mts",
        &["--environment", "ci", "--format", "json"],
    );
    assert!(output.status.success());
    let report: TestPlan = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(report.changed_files, ["alias.mts"]);
    assert!(report.unaccounted_changed_files.is_empty());
    assert!(!report.fallback_triggered);
    assert_eq!(report.selected_tests.len(), 1);
    assert_eq!(report.selected_tests[0].test_file, "changed.test.mts");
}

#[test]
fn playwright_unresolved_project_migrations_clear_strict_impacted_checks() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/playwright-unresolved-migrations");
    let root_str = root.to_str().unwrap();
    for pair in ["computed-root", "opaque-spread", "conditional-fields"] {
        let before = format!("{pair}.before.yml");
        let strict = run(&[
            "--jobs", "1", "impacted-checks", "--root", root_str, "--config", &before,
            "--changed-file", "src/unrelated.ts", "--json",
        ]);
        assert_eq!(strict.status.code(), Some(2), "{pair} before");
        assert!(strict.stdout.is_empty(), "{pair} before");

        let after = format!("{pair}.after.yml");
        let fixed = run(&[
            "--jobs", "1", "impacted-checks", "--root", root_str, "--config", &after,
            "--changed-file", "src/unrelated.ts", "--json",
        ]);
        assert!(fixed.status.success(), "{}", String::from_utf8_lossy(&fixed.stderr));
        let report: serde_json::Value = serde_json::from_str(&stdout(&fixed)).unwrap();
        assert_eq!(report["fallback_triggered"], false, "{pair} after");
    }
}
