// no-mistakes-disable-file test-correspondence: unit tests for package manifest dependency warnings under src/tests/
use no_mistakes_core::test_support::{git_commit_all, git_init, materialize_saved_fixture};
use no_mistakes_core::tests::{PlanArgs, PlanInventoryScope, TestFramework, TestPlan};
use std::path::{Path, PathBuf};

const EXPECTED_DEPS: [&str; 5] = [
    "dep-alpha",
    "dep-beta",
    "dep-delta",
    "dep-epsilon",
    "dep-gamma",
];

fn setup_workflow_devdeps_repo() -> (tempfile::TempDir, PathBuf) {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/plan-scope-workflow-devdeps");
    let fixture = materialize_saved_fixture(&source.join("fixture"));
    let root = fixture.path().canonicalize().unwrap();
    git_init(&root);
    git_commit_all(&root, "base");
    std::fs::copy(
        source.join("changes/package.json"),
        root.join("package.json"),
    )
    .unwrap();
    git_commit_all(&root, "bump root devDependencies");
    (fixture, root)
}

fn plan_args(root: &Path, framework: Option<TestFramework>, config: Option<PathBuf>) -> PlanArgs {
    PlanArgs {
        framework,
        root: root.to_path_buf(),
        config,
        tsconfig: None,
        base: Some("HEAD~1".to_string()),
        head: Some("HEAD".to_string()),
        from_git_diff: None,
        changed_file: Vec::new(),
        changed_files: None,
        changes: None,
        diff: None,
        diff_stdin: false,
        diff_command: None,
        entrypoints: Vec::new(),
        entrypoint_symbols: Vec::new(),
        include_symbols: false,
        diff_content: None,
        environment: "pullRequest".to_string(),
        limit_percent: None,
        limit_files: None,
        global_config_fallback: None,
        unresolved_config: None,
        direct_test_owner: false,
        format: None,
        json: false,
        full_warning_files: false,
        include_comment: false,
        include_glob: Vec::new(),
        configuration: None,
    }
}

fn assert_all_untraceable_warnings(plan: &TestPlan) {
    let untraceable: Vec<&str> = plan
        .warnings
        .iter()
        .filter(|warning| {
            warning.r#type == "package-dependency-untraceable" && warning.file == "package.json"
        })
        .map(|warning| warning.message.as_str())
        .collect();
    assert_eq!(untraceable.len(), EXPECTED_DEPS.len(), "{plan:#?}");
    for dep in EXPECTED_DEPS {
        assert!(
            untraceable
                .iter()
                .any(|message| message.contains(&format!("`{dep}`"))),
            "missing untraceable warning for {dep}: {untraceable:#?}"
        );
    }
}

#[test]
fn project_scoped_vitest_warns_every_untraced_root_dev_dependency() {
    let (_fixture, root) = setup_workflow_devdeps_repo();
    let plan = no_mistakes_test_plan::plan::generate_plan(&plan_args(
        &root,
        Some(TestFramework::Vitest),
        None,
    ))
    .unwrap();

    assert!(!plan.fallback_triggered, "{plan:#?}");
    assert!(plan.selected_tests.is_empty(), "{plan:#?}");
    assert_eq!(
        plan.inventory.as_ref().map(|inv| inv.scope),
        Some(PlanInventoryScope::Projects)
    );
    assert_all_untraceable_warnings(&plan);
}

#[test]
fn project_scoped_frameworkless_warns_every_untraced_root_dev_dependency_and_falls_back() {
    let (_fixture, root) = setup_workflow_devdeps_repo();

    let mut no_fallback = plan_args(&root, None, None);
    no_fallback.global_config_fallback = Some(false);
    let plan = no_mistakes_test_plan::plan::detailed_plan(&no_fallback).unwrap();
    assert!(!plan.fallback_triggered, "{plan:#?}");
    assert!(plan.selected_tests.is_empty(), "{plan:#?}");
    assert_all_untraceable_warnings(&plan);

    let mut with_fallback = plan_args(&root, None, None);
    with_fallback.global_config_fallback = Some(true);
    let fallback = no_mistakes_test_plan::plan::detailed_plan(&with_fallback).unwrap();
    assert!(fallback.fallback_triggered, "{fallback:#?}");
    let selected: Vec<&str> = fallback
        .selected_tests
        .iter()
        .map(|test| test.test_file.as_str())
        .collect();
    assert_eq!(
        selected,
        ["app/src/index.test.ts", "app/src/workflow.test.mts"]
    );
    assert_all_untraceable_warnings(&fallback);
}

#[test]
fn explicit_ci_project_restores_workflow_dev_dependency_path() {
    let (_fixture, root) = setup_workflow_devdeps_repo();
    let ci_config = root.join(".no-mistakes.with-ci-project.yml");

    for framework in [Some(TestFramework::Vitest), None] {
        let plan = no_mistakes_test_plan::plan::generate_plan(&plan_args(
            &root,
            framework,
            Some(ci_config.clone()),
        ))
        .unwrap();
        assert!(!plan.fallback_triggered, "{framework:?}: {plan:#?}");
        assert!(plan.warnings.is_empty(), "{framework:?}: {plan:#?}");
        assert_eq!(plan.selected_tests.len(), 1, "{framework:?}: {plan:#?}");
        assert_eq!(
            plan.selected_tests[0].test_file, "app/src/workflow.test.mts",
            "{framework:?}: {plan:#?}"
        );
        assert_eq!(
            plan.selected_tests[0].reasons.len(),
            EXPECTED_DEPS.len(),
            "{framework:?}: {plan:#?}"
        );
        for reason in &plan.selected_tests[0].reasons {
            assert!(
                reason.path.iter().any(|node| node == "package.json")
                    && reason
                        .path
                        .iter()
                        .any(|node| node.starts_with(".github/workflows/ci.yml")),
                "{framework:?}: {reason:#?}"
            );
        }
    }
}
