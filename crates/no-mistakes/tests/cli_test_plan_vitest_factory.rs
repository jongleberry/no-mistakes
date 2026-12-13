// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{run, stdout};
use no_mistakes::tests::TestPlan;
use std::path::PathBuf;
use std::process::Output;

fn fixture_root(sub: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/vitest-initializer-mutation")
        .join(sub)
}

fn run_vitest_plan(sub: &str, changed: &str, extra: &[&str]) -> Output {
    let root = fixture_root(sub);
    let mut args = vec![
        "--jobs",
        "1",
        "tests",
        "plan",
        "vitest",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        changed,
        "--json",
    ];
    args.extend_from_slice(extra);
    run(&args)
}

#[test]
fn vitest_factory_initializer_mutation_warns_by_default_and_errors_in_strict_mode() {
    let output = run_vitest_plan("fixture", "backend/good.mock.test.mts", &[]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let report: TestPlan = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(report.fallback_triggered, "{report:#?}");
    assert_eq!(
        report.fallback_reason.as_deref(),
        Some("Vitest projects could not be resolved statically")
    );
    assert_eq!(report.warnings.len(), 1, "{report:#?}");
    assert_eq!(report.warnings[0].r#type, "test-config-fallback");
    assert_eq!(report.warnings[0].file, "vitest.config.mts");
    assert_eq!(report.warnings[0].line, Some(6));
    assert!(stderr.contains("Warning: vitest.config.mts:6:"), "{stderr}");

    let known = run_vitest_plan("fixture", "backend/good.test.mts", &[]);
    assert!(known.status.success());
    let known_report: TestPlan = serde_json::from_str(&stdout(&known)).unwrap();
    assert!(known_report.fallback_triggered);
    assert_eq!(known_report.selected_tests.len(), 1);
    assert_eq!(known_report.selected_tests[0].test_file, "backend/good.test.mts");

    let strict = run_vitest_plan(
        "fixture",
        "backend/good.mock.test.mts",
        &["--unresolved-config", "error"],
    );
    let strict_stderr = String::from_utf8_lossy(&strict.stderr);
    assert!(!strict.status.success(), "{strict_stderr}");
    assert!(strict.stdout.is_empty());
    assert!(strict_stderr.contains("vitest.config.mts:6:"), "{strict_stderr}");
    assert!(
        strict_stderr.contains("Cannot determine all Vitest projects"),
        "{strict_stderr}"
    );
}

#[test]
fn vitest_static_spread_factory_selects_mock_without_warnings() {
    let output = run_vitest_plan(
        "static-spread",
        "backend/good.mock.test.mts",
        &["--unresolved-config", "error"],
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let report: TestPlan = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(!report.fallback_triggered, "{report:#?}");
    assert!(report.warnings.is_empty(), "{report:#?}");
    assert_eq!(report.selected_tests.len(), 1);
    assert_eq!(
        report.selected_tests[0].test_file,
        "backend/good.mock.test.mts"
    );
}

#[test]
fn vitest_workspace_factory_mutation_warns_and_errors_in_strict_mode() {
    let output = run_vitest_plan("workspace", "backend/good.mock.test.mts", &[]);
    assert!(output.status.success());
    let report: TestPlan = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(report.fallback_triggered);
    assert_eq!(report.warnings[0].r#type, "test-config-fallback");
    assert_eq!(report.warnings[0].file, "vitest.workspace.mts");
    assert_eq!(report.warnings[0].line, Some(9));

    let strict = run_vitest_plan(
        "workspace",
        "backend/good.mock.test.mts",
        &["--unresolved-config", "error"],
    );
    assert!(!strict.status.success());
    assert!(strict.stdout.is_empty());
}

#[test]
fn vitest_factory_mutation_is_reported_by_tests_impact() {
    let root = fixture_root("fixture");
    let output = run(&[
        "--jobs",
        "1",
        "tests",
        "impact",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
        "backend/good.test.mts",
    ]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let report: TestPlan = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(report.fallback_triggered, "{report:#?}");
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.r#type == "test-config-fallback" && w.file == "vitest.config.mts"),
        "{report:#?}"
    );
}
