use super::framework_args;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::test_support::{git_commit_all, git_init, materialize_saved_fixture};
use no_mistakes_core::tests::prepared_plan::PreparedTestPlanRequest;
use no_mistakes_core::tests::TestFramework;
use no_mistakes_test_plan::plan::{detailed_plan, generate_plan, generate_plan_with_prepared};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

#[test]
fn non_framework_plan_reuses_prepared_runner_config_facts_and_filter() {
    let source = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/parser-count/non-framework-prepared-plan"),
    );
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = framework_args(&root, TestFramework::Vitest);
    args.framework = None;
    no_mistakes_core::ast::begin_parse_count(&root);
    let plan = generate_plan(&args).unwrap();
    let counts = no_mistakes_core::ast::finish_parse_count(&root);
    assert!(plan
        .selected_tests
        .iter()
        .any(|test| test.test_file == "src/unit.test.ts"));
    assert_eq!(counts.len(), 6, "{counts:#?}");
    assert!(counts.values().all(|count| *count == 1), "{counts:#?}");
}

#[test]
fn framework_plans_pre_filter_endpoints_and_parse_each_config_once() {
    let source = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/runner-isolation"),
    );

    for (framework, expected_test) in [
        (TestFramework::Vitest, "tests/unit.test.mts"),
        (TestFramework::Playwright, "e2e/unit.spec.mts"),
    ] {
        let fixture = materialize_saved_fixture(&source);
        let root = fixture.path().canonicalize().unwrap();
        let args = framework_args(&root, framework);
        no_mistakes_core::ast::begin_parse_count(&root);
        let plan = detailed_plan(&args).unwrap();
        let counts = no_mistakes_core::ast::finish_parse_count(&root);

        assert_eq!(plan.selected_tests.len(), 1, "{framework:?}");
        assert_eq!(
            plan.selected_tests[0].test_file, expected_test,
            "{framework:?} must terminate only at its own discovered tests"
        );
        assert!(
            plan.selected_tests
                .iter()
                .all(|test| !test.reasons.is_empty()),
            "every selected test must retain explainable graph provenance"
        );
        assert_eq!(
            counts.get(&root.join("vitest.config.ts")),
            Some(&1),
            "{counts:#?}"
        );
        assert_eq!(
            counts.get(&root.join("playwright.config.ts")),
            Some(&1),
            "{counts:#?}"
        );
        assert!(
            counts.values().all(|count| *count == 1),
            "one prepared plan must parse every TypeScript file at most once: {counts:#?}"
        );
    }
}

#[test]
fn controller_free_plans_do_not_reparse_controller_bodies() {
    let source = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/server-routes/mount-prefixes/controller-plain"),
    );
    for (framework, changed) in [
        (TestFramework::Java, "java/Plain.java"),
        (TestFramework::Kotlin, "kotlin/Plain.kt"),
        (TestFramework::Php, "php/src/Plain.php"),
    ] {
        let fixture = materialize_saved_fixture(&source);
        let root = fixture.path().canonicalize().unwrap();
        let mut args = framework_args(&root, framework);
        args.changed_file = vec![root.join(changed)];
        no_mistakes_core::ast::begin_parse_count(&root);
        generate_plan(&args).unwrap();
        let counts = no_mistakes_core::ast::finish_parse_count(&root);
        assert!(
            counts.values().all(|count| *count <= 1),
            "{framework:?} parsed a controller body more than once: {counts:#?}"
        );
    }
}

#[test]
fn dotnet_keeps_javascript_dependency_files_without_js_fallback() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/package-manifest-plan/fixture");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    git_init(&root);
    git_commit_all(&root, "base");
    let manifest = root.join("workspaces/a/package.json");
    std::fs::copy(root.join("changes/workspace-a-package.json"), &manifest).unwrap();
    let mut args = framework_args(&root, TestFramework::Dotnet);
    args.base = Some("HEAD".to_string());
    args.changed_file = vec![manifest.clone()];
    args.global_config_fallback = Some(true);

    let prepared = PreparedTestPlanRequest::prepare(&args).unwrap();
    assert!(prepared.package_manifest_analysis.handles(&manifest));
    assert!(prepared
        .planning_changed_files(Some(TestFramework::Dotnet))
        .contains(&manifest));
    assert!(!prepared.is_dependency_only_manifest(&manifest, Some(TestFramework::Dotnet)));
    let plan = generate_plan_with_prepared(prepared.args(), &prepared, None).unwrap();
    assert!(!plan.fallback_triggered, "{plan:#?}");
}

#[test]
fn vitest_keeps_swift_dependency_manifests_available_to_its_triggers() {
    let (fixture, root, manifest) = swift_fixture();
    std::fs::copy(root.join("changes/core-added-dependency.swift"), &manifest).unwrap();
    let prepared = prepared_vitest_request(&root, manifest.clone());

    assert!(prepared.swift_manifest_analysis.handles(&manifest));
    assert!(prepared
        .swift_manifest_analysis
        .dependency_only_files()
        .contains(&manifest));
    assert!(prepared
        .planning_changed_files(Some(TestFramework::Vitest))
        .contains(&manifest));
    assert!(!prepared.is_dependency_only_manifest(&manifest, Some(TestFramework::Vitest)));
    let plan = generate_plan_with_prepared(prepared.args(), &prepared, None).unwrap();
    assert!(!plan.fallback_triggered, "{plan:#?}");
    drop(fixture);
}

#[test]
fn swift_diagnostic_does_not_force_an_unrelated_vitest_fallback() {
    let (fixture, root, manifest) = swift_fixture();
    let dynamic = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-manifest-diff/fixture/dynamic.swift");
    std::fs::copy(dynamic, &manifest).unwrap();
    let mut args = framework_args(&root, TestFramework::Vitest);
    args.base = Some("HEAD".to_string());
    args.changed_file = vec![manifest];
    args.global_config_fallback = Some(true);

    let prepared = PreparedTestPlanRequest::prepare(&args).unwrap();
    assert!(prepared.swift_manifest_analysis.fallback_triggered);
    let plan = generate_plan_with_prepared(prepared.args(), &prepared, None).unwrap();

    assert!(!plan.fallback_triggered, "{plan:#?}");
    drop(fixture);
}

fn swift_fixture() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-native-topology/fixture");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    git_init(&root);
    git_commit_all(&root, "base");
    let manifest = root.join("swift-clients/core/Package.swift");
    (fixture, root, manifest)
}

fn prepared_vitest_request(root: &Path, changed: PathBuf) -> PreparedTestPlanRequest {
    let mut args = framework_args(root, TestFramework::Vitest);
    args.base = Some("HEAD".to_string());
    args.changed_file = vec![changed];
    args.global_config_fallback = Some(true);
    PreparedTestPlanRequest::prepare(&args).unwrap()
}

#[test]
fn cargo_unaccounted_fallback_builds_one_view() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/test-plan/cargo-workspace-plan/view-reuse");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = framework_args(&root, TestFramework::Cargo);
    args.environment = "ci".into();
    args.changed_file = vec![root.join("a/input.txt")];
    let prepared = PreparedTestPlanRequest::prepare(&args).unwrap();
    let plan = generate_plan_with_prepared(&args, &prepared, None).unwrap();
    assert!(plan.fallback_triggered);
    assert_eq!(plan.unaccounted_changed_files, ["a/input.txt"]);
    assert_eq!(prepared.cargo_view_builds.load(Ordering::Relaxed), 1);
}

#[test]
fn scoped_project_plan_parses_only_in_scope_files_once() {
    let source = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/plan-scope-inventory"),
    );

    for (framework, changed_rel) in [
        (TestFramework::Vitest, "app/src/core/calc.ts"),
        (TestFramework::Playwright, "e2e/home.spec.ts"),
    ] {
        let fixture = materialize_saved_fixture(&source);
        let root = fixture.path().canonicalize().unwrap();
        let mut args = framework_args(&root, framework);
        args.changed_file = vec![root.join(changed_rel)];
        no_mistakes_core::ast::begin_parse_count(&root);
        let plan = detailed_plan(&args).unwrap();
        let counts = no_mistakes_core::ast::finish_parse_count(&root);

        assert!(!plan.selected_tests.is_empty(), "{framework:?}: {plan:#?}");
        assert!(
            counts.values().all(|count| *count == 1),
            "{framework:?} must parse each analyzed file at most once: {counts:#?}"
        );
        for excluded in [
            "unrelated/noise-a.ts",
            "unrelated/noise-b.ts",
            "unrelated/noise-c.ts",
            "shared/unused.ts",
            "archive/legacy.ts",
            "archive/legacy.test.ts",
            "api/migrations/001_init.ts",
        ] {
            assert!(
                !counts.contains_key(&root.join(excluded)),
                "{framework:?} must not parse out-of-scope or skipped file {excluded}: {counts:#?}"
            );
        }
        assert!(
            counts.contains_key(&root.join("shared/format.ts")),
            "{framework:?} must follow imported dependency shared/format.ts: {counts:#?}"
        );
    }
}

#[test]
fn mixed_type_import_closure_selects_tests_for_type_and_runtime_targets() {
    let source = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/importers/dual-type-target"),
    );
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();

    for changed in ["packages/api/types.ts", "packages/api/runtime.ts"] {
        let mut args = framework_args(&root, TestFramework::Vitest);
        args.changed_file = vec![root.join(changed)];
        let prepared = PreparedTestPlanRequest::prepare(&args).unwrap();
        let plan = generate_plan_with_prepared(prepared.args(), &prepared, None).unwrap();

        assert!(!plan.fallback_triggered, "{changed} fell back: {plan:#?}");
        assert!(
            plan.selected_tests
                .iter()
                .any(|test| test.test_file == "tests/dual-label.test.ts"),
            "{changed} did not select the mixed consumer test: {plan:#?}"
        );
    }
}

#[test]
fn cargo_scoped_and_repository_plans_skip_build_output_warning_in_plan() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/cargo-build-output-warning");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    git_init(&root);
    git_commit_all(&root, "init");

    let mut scoped = framework_args(&root, TestFramework::Cargo);
    scoped.changed_file = vec![root.join("web/catalog.ts")];
    let scoped_request = PreparedTestPlanRequest::prepare(&scoped).unwrap();
    let scoped_plan = generate_plan_with_prepared(&scoped, &scoped_request, None).unwrap();
    assert!(!scoped_plan.fallback_triggered);
    assert_eq!(scoped_plan.selected_tests.len(), 1);
    assert_eq!(scoped_plan.selected_tests[0].test_file, "src/lib.rs");
    assert!(
        scoped_plan.warnings.is_empty(),
        "{:#?}",
        scoped_plan.warnings
    );

    let mut repo_only = scoped.clone();
    repo_only.config = Some(root.join("repo-only.yml"));
    let repo_request = PreparedTestPlanRequest::prepare(&repo_only).unwrap();
    let repo_plan = generate_plan_with_prepared(&repo_only, &repo_request, None).unwrap();
    assert!(!repo_plan.fallback_triggered);
    assert_eq!(repo_plan.selected_tests.len(), 1);
    assert_eq!(repo_plan.selected_tests[0].test_file, "src/lib.rs");
    assert!(repo_plan.warnings.is_empty(), "{:#?}", repo_plan.warnings);

    let mut vitest = framework_args(&root, TestFramework::Vitest);
    vitest.changed_file = vec![root.join("web/catalog.ts")];
    let vitest_request = PreparedTestPlanRequest::prepare(&vitest).unwrap();
    let vitest_plan = generate_plan_with_prepared(&vitest, &vitest_request, None).unwrap();
    assert!(
        vitest_plan
            .warnings
            .iter()
            .any(|warning| warning.r#type == "build-output-imports-skipped"),
        "{:#?}",
        vitest_plan.warnings
    );
}

#[test]
fn cargo_keeps_included_typescript_without_traversing_javascript_calls() {
    let source =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/cargo-scoped-ts");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = framework_args(&root, TestFramework::Cargo);
    args.changed_file = vec![root.join("web/data.ts")];
    let request = PreparedTestPlanRequest::prepare(&args).unwrap();
    let plan = generate_plan_with_prepared(&args, &request, None).unwrap();
    assert!(!plan.fallback_triggered);
    assert_eq!(plan.selected_tests.len(), 1);
    assert_eq!(plan.selected_tests[0].test_file, "src/lib.rs");
}
