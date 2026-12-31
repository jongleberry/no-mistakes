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
        "--full-suite-threshold=off",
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
    assert_eq!(
        known_report.selected_tests[0].test_file,
        "backend/good.test.mts"
    );

    let strict = run_vitest_plan(
        "fixture",
        "backend/good.mock.test.mts",
        &["--unresolved-config", "error"],
    );
    let strict_stderr = String::from_utf8_lossy(&strict.stderr);
    assert!(!strict.status.success(), "{strict_stderr}");
    assert!(strict.stdout.is_empty());
    assert!(
        strict_stderr.contains("vitest.config.mts:6:"),
        "{strict_stderr}"
    );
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

#[test]
fn vitest_precision_fixtures_match_snapshot_and_strict_mode() {
    let mut reports = serde_json::Map::new();
    for (sub, changed, expect_fallback, expect_selected) in [
        (
            "star-ambient",
            "backend/good.test.mts",
            false,
            vec!["backend/good.test.mts"],
        ),
        (
            "star-runtime",
            "backend/good.test.mts",
            true,
            vec!["backend/good.test.mts"],
        ),
        (
            "star-type-alias",
            "backend/good.test.mts",
            false,
            vec!["backend/good.test.mts"],
        ),
        (
            "star-value-alias",
            "backend/good.test.mts",
            true,
            vec!["backend/good.test.mts"],
        ),
        (
            "star-erased-factory",
            "backend/good.test.mts",
            false,
            vec!["backend/good.test.mts"],
        ),
        (
            "star-runtime-factory",
            "backend/good.test.mts",
            true,
            vec!["backend/good.test.mts"],
        ),
        (
            "star-binding",
            "backend/good.test.mts",
            true,
            vec!["backend/good.test.mts"],
        ),
        (
            "star-diamond",
            "backend/good.test.mts",
            false,
            vec!["backend/good.test.mts"],
        ),
        (
            "star-namespace",
            "backend/good.test.mts",
            true,
            vec!["backend/good.test.mts"],
        ),
        (
            "star-default",
            "backend/good.test.mts",
            true,
            vec!["backend/good.test.mts"],
        ),
        (
            "star-ambiguous",
            "backend/good.test.mts",
            true,
            vec!["backend/good.test.mts"],
        ),
        (
            "star-explicit",
            "backend/good.test.mts",
            true,
            vec!["backend/good.test.mts"],
        ),
        (
            "star-local",
            "backend/good.test.mts",
            true,
            vec!["backend/good.test.mts"],
        ),
        (
            "star-getter",
            "backend/good.test.mts",
            true,
            vec!["backend/good.test.mts"],
        ),
        (
            "star-method",
            "backend/good.test.mts",
            false,
            vec!["backend/good.test.mts"],
        ),
        (
            "imported-getter-spread",
            "backend/good.mock.test.mts",
            true,
            vec!["backend/good.mock.test.mts"],
        ),
        (
            "conditional-projects-override",
            "backend/good.test.mts",
            true,
            vec!["backend/good.test.mts"],
        ),
        (
            "explicit-empty-fallback",
            "integration/api.test.mts",
            true,
            vec!["integration/api.test.mts"],
        ),
        (
            "nested-spread-extends",
            "setup.mts",
            true,
            vec!["backend/good.test.mts"],
        ),
    ] {
        let output = run_vitest_plan(sub, changed, &[]);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{sub}: {stderr}");
        let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        assert_eq!(report["fallback_triggered"], expect_fallback, "{sub}");
        let selected: Vec<&str> = report["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t["test_file"].as_str())
            .collect();
        assert_eq!(selected, expect_selected, "{sub}");
        reports.insert(sub.to_owned(), report);

        let strict = run_vitest_plan(sub, changed, &["--unresolved-config", "error"]);
        if expect_fallback {
            assert!(!strict.status.success(), "{sub} should fail strict mode");
            assert!(strict.stdout.is_empty(), "{sub}");
        } else {
            assert!(strict.status.success(), "{sub}: {strict:?}");
        }
    }
    insta::assert_snapshot!(
        "vitest_precision_fixtures_selected_tests",
        serde_json::to_string_pretty(&reports).unwrap()
    );
}

#[test]
fn vitest_discovery_directory_limits_globs_without_moving_setup_files() {
    for changed in ["count.ts", "prepare.ts"] {
        let output = run_vitest_plan("discovery-dir", changed, &[]);
        assert!(output.status.success(), "{output:?}");
        let plan: TestPlan = serde_json::from_str(&stdout(&output)).unwrap();
        assert_eq!(
            plan.selected_tests.len(),
            1,
            "{changed}: {}",
            stdout(&output)
        );
        assert_eq!(plan.selected_tests[0].test_file, "unit/count.test.ts");
    }
}

#[test]
fn vitest_discovery_directory_falls_back_when_dynamic() {
    let output = run_vitest_plan("dynamic-dir", "count.ts", &[]);
    assert!(output.status.success(), "{output:?}");
    let plan: TestPlan = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(plan.fallback_triggered);
    assert_eq!(plan.warnings[0].r#type, "test-config-fallback");
    assert_eq!(plan.selected_tests[0].test_file, "unit/count.test.ts");
}

#[test]
fn vitest_discovery_directory_agrees_across_impact_queries() {
    let query = |fixture: &str, args: &[&str]| {
        let root = fixture_root(fixture);
        let mut args = args.to_vec();
        args.extend(["--root", root.to_str().unwrap(), "--json"]);
        let output = run(&args);
        assert!(output.status.success(), "{output:?}");
        serde_json::from_str::<serde_json::Value>(&stdout(&output)).unwrap()
    };
    let args = ["importers", "count.ts", "--tests"];
    let importers = query("discovery-dir", &args);
    assert_eq!(
        importers["directImporters"],
        serde_json::json!(["browser/panel.spec.ts", "unit/count.test.ts"])
    );
    let checks = query("discovery-dir", &["impacted-checks", "count.ts"]);
    let expected = serde_json::json!(["unit/count.test.ts"]);
    assert_eq!(importers["testImpact"]["tests"], expected);
    assert_eq!(checks["checks"][0]["files"], expected);
    assert_eq!(query("dynamic-dir", &args)["testImpact"]["tests"], expected);
}

#[test]
fn vitest_json_discovery_directory_uses_the_runner_cwd() {
    for fixture in ["json-reference", "json-inline"] {
        let output = run_vitest_plan(fixture, "pkg/count.ts", &[]);
        assert!(output.status.success(), "{output:?}");
        let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        assert_eq!(plan["fallback_triggered"], false, "{fixture}: {plan}");
        assert_eq!(plan["warnings"], serde_json::json!([]), "{fixture}: {plan}");
        let tests = plan["selected_tests"].as_array().unwrap();
        assert_eq!(tests.len(), 1, "{fixture}: {plan}");
        assert_eq!(tests[0]["test_file"], "pkg/unit/count.test.ts");
        assert_eq!(tests[0]["targets"][0]["cwd"], "pkg");
    }
}

#[test]
fn vitest_json_discovery_directory_defaults_to_repository_root() {
    let config = fixture_root("json-reference").join("unmapped.yml");
    let output = run_vitest_plan(
        "json-reference",
        "pkg/count.ts",
        &["--config", config.to_str().unwrap()],
    );
    assert!(output.status.success(), "{output:?}");
    let plan: TestPlan = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(!plan.fallback_triggered);
    assert!(plan.selected_tests.is_empty(), "{}", stdout(&output));
}
