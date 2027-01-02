use super::frameworks::framework_present;
use super::generate::{generate_impacted_checks_with_stats, plan_args_for};
use super::*;
use no_mistakes_core::config::v2::schema::NoMistakesConfig;
use no_mistakes_core::tests::TestFramework;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod coverage;
mod generic_checks;
mod lang_frameworks;
mod runner_isolation;
mod swift_runner;
mod timeout;

fn fixture() -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/impacted-checks/basic"),
    )
}

fn multi_framework_fixture() -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/impacted-checks/multi-framework"),
    )
}

fn generic_only_fixture() -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/impacted-checks/generic-only"),
    )
}

fn generic_only_config() -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/impacted-checks/generic-only.no-mistakes.yml"),
    )
}

fn args(files: &[&str]) -> ImpactedChecksArgs {
    ImpactedChecksArgs {
        files: files.iter().map(PathBuf::from).collect(),
        root: fixture(),
        config: None,
        tsconfig: None,
        base: None,
        head: None,
        changed_file: Vec::new(),
        changed_files: None,
        diff: None,
        diff_stdin: false,
        diff_command: None,
        diff_content: None,
        format: None,
        json: false,
        environment: "pre-push".to_string(),
        generic_only: false,
        skip_always: false,
        timings: false,
        full_warning_files: false,
        diagnose_empty: false,
        configuration: None,
    }
}

fn fanout_fixture() -> tempfile::TempDir {
    no_mistakes_core::test_support::materialize_gitignore_fixture("test-plan-fanout")
}

fn fanout_args(root: &Path) -> ImpactedChecksArgs {
    ImpactedChecksArgs {
        files: vec![PathBuf::from("src/shared.ts")],
        root: root.to_path_buf(),
        config: None,
        tsconfig: None,
        base: None,
        head: None,
        changed_file: Vec::new(),
        changed_files: None,
        diff: None,
        diff_stdin: false,
        diff_command: None,
        diff_content: None,
        format: None,
        json: false,
        environment: "pre-push".to_string(),
        generic_only: false,
        skip_always: false,
        timings: false,
        full_warning_files: false,
        diagnose_empty: false,
        configuration: None,
    }
}

fn command_strings(report: &ImpactedChecksReport) -> Vec<String> {
    report.checks.iter().map(|c| c.command.join(" ")).collect()
}

#[test]
fn multi_file_change_selects_all_configured_frameworks() {
    let mut a = args(&[
        "src/value.ts",
        "dotnet/src/App/Value.cs",
        "swift/App/Sources/App/Value.swift",
    ]);
    a.root = multi_framework_fixture();

    let (report, stats) = generate_impacted_checks_with_stats(&a).unwrap();

    assert_eq!(
        report.changed_files,
        vec![
            "dotnet/src/App/Value.cs".to_string(),
            "src/value.ts".to_string(),
            "swift/App/Sources/App/Value.swift".to_string(),
        ]
    );
    assert_eq!(
        command_strings(&report),
        vec![
            "dotnet test dotnet/tests/App.Tests/App.Tests.csproj --no-restore --filter FullyQualifiedName~ValueTests".to_string(),
            "playwright test e2e/value\\.spec\\.ts --project e2e".to_string(),
            r"swift test --package-path swift/App --filter ^AppTests\.(ValueTests)/".to_string(),
            "vitest --project unit src/value.test.ts".to_string(),
        ]
    );
    assert!(report.warnings.is_empty());
    assert!(!report.fallback_triggered);
    assert_eq!(stats.framework_discoveries, 4);
    assert_eq!(stats.graph_builds, 1);
}

#[test]
fn all_environments_skip_the_shared_graph() {
    let mut a = args(&["src/value.ts"]);
    a.root = multi_framework_fixture();
    a.config = Some(a.root.join("all.no-mistakes.yml"));

    let (report, stats) = generate_impacted_checks_with_stats(&a).unwrap();

    assert_eq!(report.checks.len(), 4);
    assert!(report.fallback_triggered);
    assert_eq!(stats.framework_discoveries, 4);
    assert_eq!(stats.graph_builds, 0);
}

#[test]
fn source_change_yields_test_lint_and_typecheck() {
    let report = generate_impacted_checks(&args(&["src/foo.ts"])).unwrap();
    let commands = command_strings(&report);
    assert!(commands.contains(&"pnpm exec eslint src/foo.ts".to_string()));
    assert!(commands.contains(&"pnpm exec tsc --noEmit".to_string()));
    assert!(commands.contains(&"vitest --project unit src/foo.test.ts".to_string()));
    // prettier (**/*.md) does not match → omitted.
    assert!(!commands.iter().any(|c| c.contains("prettier")));
}

#[test]
fn test_file_change_is_excluded_from_eslint() {
    let report = generate_impacted_checks(&args(&["src/foo.test.ts"])).unwrap();
    let commands = command_strings(&report);
    // eslint excludes src/**/*.test.ts.
    assert!(!commands.iter().any(|c| c.contains("eslint")));
    assert!(commands.contains(&"pnpm exec tsc --noEmit".to_string()));
    assert!(commands.contains(&"vitest --project unit src/foo.test.ts".to_string()));
}

#[test]
fn duplicate_inputs_are_deduped() {
    let mut a = args(&["src/foo.ts"]);
    a.changed_file = vec![PathBuf::from("src/foo.ts")];
    let report = generate_impacted_checks(&a).unwrap();
    let commands = command_strings(&report);
    let unique: BTreeSet<_> = commands.iter().collect();
    assert_eq!(commands.len(), unique.len());
}

#[test]
fn renders_every_format() {
    let report = generate_impacted_checks(&args(&["src/foo.ts"])).unwrap();
    // Exercise the report's derived Clone/PartialEq/Debug.
    assert_eq!(report, report.clone());
    assert!(!format!("{report:?}").is_empty());
    assert!(render(&report, Format::Json)
        .unwrap()
        .contains("\"checks\""));
    assert!(render(&report, Format::Yml).unwrap().contains("checks:"));
    assert!(render(&report, Format::Paths)
        .unwrap()
        .contains("vitest --project unit"));
    assert!(render(&report, Format::Md).unwrap().contains("- pnpm exec"));
    assert!(render(&report, Format::Human)
        .unwrap()
        .contains("pnpm exec"));
}

#[test]
fn empty_results_are_classified_and_rendered_in_every_format() {
    let no_files = generate_impacted_checks(&args(&[])).unwrap();
    assert_eq!(
        no_files.empty_result,
        Some(ImpactedChecksEmptyResult {
            code: "no-changed-files".to_string(),
            message: "No changed files were provided.".to_string(),
        })
    );
    let no_checks = generate_impacted_checks(&args(&["src/style.css"])).unwrap();
    assert_eq!(
        no_checks
            .empty_result
            .as_ref()
            .map(|empty| empty.code.as_str()),
        Some("no-impacted-checks")
    );
    assert!(generate_impacted_checks(&args(&["src/foo.ts"]))
        .unwrap()
        .empty_result
        .is_none());

    for report in [&no_files, &no_checks] {
        assert!(render(report, Format::Json)
            .unwrap()
            .contains("empty_result"));
        assert!(render(report, Format::Yml)
            .unwrap()
            .contains("empty_result:"));
        assert!(render(report, Format::Paths).unwrap().is_empty());
        assert!(render(report, Format::Md)
            .unwrap()
            .contains("No checks for the changed files."));
        assert!(render(report, Format::Human)
            .unwrap()
            .contains("No checks for the changed files."));
    }
}

#[test]
fn empty_result_diagnosis_does_not_add_analysis_work() {
    let mut empty = args(&[]);
    empty.root = multi_framework_fixture();
    let (report, stats) = generate_impacted_checks_with_stats(&empty).unwrap();
    assert_eq!(
        report.empty_result.as_ref().unwrap().code,
        "no-changed-files"
    );
    // Empty-result classification is a projection over the prepared report;
    // it must not trigger another framework discovery or graph build.
    assert_eq!(stats.framework_discoveries, 4);
    // The configured plan itself needs one graph even for an empty changed set;
    // classification must not build a second one.
    assert_eq!(stats.graph_builds, 1);
}

#[test]
fn run_executes() {
    let mut a = args(&["src/foo.ts"]);
    a.json = true;
    assert_eq!(run(a).unwrap(), ExitCode::SUCCESS);
}

#[test]
fn framework_present_detects_config_file() {
    let autodetect = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/impacted-checks/autodetect"),
    );
    let config = NoMistakesConfig::default();
    let visible = no_mistakes_core::codebase::ts_source::discover_visible_paths(&autodetect);
    // vitest.config.mts exists at root → Vitest is present without explicit config.
    assert!(framework_present(
        &autodetect,
        &config,
        TestFramework::Vitest,
        &visible,
    ));
    // No playwright.config / swift config → absent.
    assert!(!framework_present(
        &autodetect,
        &config,
        TestFramework::Playwright,
        &visible,
    ));
    assert!(!framework_present(
        &autodetect,
        &config,
        TestFramework::Swift,
        &visible,
    ));

    // testPlan full-suite triggers alone mark the framework present (no config
    // file needed): the basic fixture root has no vitest.config file.
    use no_mistakes_core::config::v2::schema::TestPlanIgnoredChangedTestsFramework;
    let mut plan_config = NoMistakesConfig::default();
    plan_config
        .test_plan
        .vitest
        .full_suite_triggers
        .ignore_changed_tests
        .push(TestPlanIgnoredChangedTestsFramework::Vitest);
    assert!(framework_present(
        &fixture(),
        &plan_config,
        TestFramework::Vitest,
        &[],
    ));
}

#[cfg(feature = "test-instrumentation")]
#[test]
fn framework_detection_normalizes_each_visible_path_once() {
    use no_mistakes_core::codebase::ts_resolver::catalog_membership_work::WORK;

    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/impacted-checks/autodetect"),
    );
    let visible = no_mistakes_core::codebase::ts_source::discover_visible_paths(&root);
    let config = NoMistakesConfig::default();
    for (framework, present) in [
        (TestFramework::Vitest, true),
        (TestFramework::Playwright, false),
    ] {
        WORK.set((0, 0));
        assert_eq!(
            framework_present(&root, &config, framework, &visible),
            present
        );
        assert_eq!(WORK.get().0, visible.len(), "{framework:?}");
    }
}

#[test]
fn framework_present_ignores_ignored_auto_configs_but_keeps_explicit_config_authority() {
    let fixture = no_mistakes_core::test_support::materialize_gitignore_fixture("pass3-visibility");
    no_mistakes_core::test_support::git_init(fixture.path());
    no_mistakes_core::test_support::git_add_all(fixture.path());
    let visible = no_mistakes_core::codebase::ts_source::discover_visible_paths(fixture.path());
    let config = NoMistakesConfig::default();

    assert!(!framework_present(
        fixture.path(),
        &config,
        TestFramework::Vitest,
        &visible,
    ));
    assert!(!framework_present(
        fixture.path(),
        &config,
        TestFramework::Playwright,
        &visible,
    ));

    let mut explicit = config;
    explicit.tests.vitest.configs = Some(no_mistakes_core::config::v2::schema::StringOrList::One(
        "vitest.config.ts".to_string(),
    ));
    assert!(framework_present(
        fixture.path(),
        &explicit,
        TestFramework::Vitest,
        &visible,
    ));
}

#[test]
fn multi_framework_fanout_matches_direct_framework_plans() {
    let fixture = fanout_fixture();
    let args = fanout_args(fixture.path());
    let report = generate_impacted_checks(&args).unwrap();

    let actual: BTreeSet<Vec<String>> = report
        .checks
        .iter()
        .filter(|check| check.kind == CheckKind::Test)
        .map(|check| check.command.clone())
        .collect();
    let mut direct = BTreeSet::new();
    for framework in [TestFramework::Vitest, TestFramework::Playwright] {
        let plan = crate::plan::detailed_plan(&plan_args_for(&args, Some(framework)))
            .expect("direct framework plan should succeed");
        for selected in plan.selected_tests {
            for target in selected.targets {
                let mut command = target.base_command;
                command.extend(target.runner_args);
                direct.insert(command);
            }
        }
    }

    assert_eq!(actual, direct);
    assert_eq!(actual.len(), 2, "{actual:?}");
    assert!(actual
        .iter()
        .flatten()
        .all(|part| !part.contains("ignored")));
}

#[test]
fn timing_tracker_emits_progress_without_diagnostics_observer() {
    assert!(no_mistakes_core::diagnostics::current().is_none());

    let mut successful = super::timing::TimingTracker::new(true, false);
    successful.run_phase("success", || Ok(())).unwrap();
    successful.finish_total();
    assert!(successful.into_timings().is_none());

    let mut failed = super::timing::TimingTracker::new(true, false);
    let error = failed
        .run_phase::<()>("failure", || anyhow::bail!("expected failure"))
        .unwrap_err();
    failed.fail_total();

    assert_eq!(error.to_string(), "expected failure");
    assert!(failed.into_timings().is_none());
}

#[path = "architecture_tests.rs"]
mod architecture;

#[test]
fn mixed_plans_keep_only_uncovered_changes() {
    let [direct, transitive] = ["web/specs/fold-card.spec.ts", "web/paper.ts"].map(|changed| {
        let mut input = args(&[changed, "shelf.txt"]);
        input.root = fixture().with_file_name("mixed-python-playwright");
        let report = generate_impacted_checks(&input).unwrap();
        let misses = report
            .warnings
            .iter()
            .filter(|warning| warning.r#type == "unaccounted-change")
            .map(|warning| warning.file.as_str())
            .collect::<Vec<_>>();
        assert_eq!(misses, ["shelf.txt"], "{changed}");
        serde_json::json!({ "checks": report.checks, "warnings": report.warnings })
    });
    assert_eq!(direct, transitive);
    insta::assert_snapshot!(
        "mixed_python_playwright",
        serde_json::to_string_pretty(&direct).unwrap()
    );
}

#[test]
fn mixed_plans_name_the_runner_for_environment_warnings() {
    let mut input = args(&[".env"]);
    input.root = multi_framework_fixture();
    let report = generate_impacted_checks(&input).unwrap();
    assert!(report
        .warnings
        .iter()
        .any(|warning| warning.r#type == "runner-environment-unaccounted"
            && warning.message.starts_with("Vitest:")));
}

#[test]
fn mixed_plans_keep_rails_gem_warnings() {
    let files = ["Gemfile.lock", "sample.gemspec"];
    let mut input = args(&files);
    input.root = fixture().with_file_name("mixed-rails");
    let report = generate_impacted_checks(&input).unwrap();

    assert_eq!(report.checks[0].files, ["version_test.go"]);
    // Go covers both files, so Python's ordinary misses should disappear.
    assert_eq!(report.warnings.len(), files.len());
    for (warning, file) in report.warnings.iter().zip(files) {
        assert_eq!(warning.file, file);
        assert_eq!(warning.r#type, "unaccounted-change");
        assert!(warning.message.starts_with("Rails:"));
        assert!(warning.message.contains("changed gem"));
    }
}
