use super::render::target_command;
use super::*;
use no_mistakes_core::tests::TestPlan;
use std::path::PathBuf;

fn projects_fixture() -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-config/vitest-projects-target"),
    )
}

#[test]
fn cargo_targets_resolve_explicit_library_entries_without_discovering_them_as_tests() {
    let fixture_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan");
    for name in [
        "cargo-inline-lib-target",
        "cargo-inline-lib-target-clean-twin",
    ] {
        let root =
            no_mistakes_core::codebase::ts_resolver::normalize_path(&fixture_root.join(name));
        let report = generate_targets(&TargetsArgs {
            framework: TestFramework::Cargo,
            files: vec![PathBuf::from("src/lib.rs")],
            root: root.clone(),
            config: None,
            format: None,
            json: false,
        })
        .unwrap();
        assert!(report.warnings.is_empty());
        assert_eq!(report.tests.len(), 1);
        assert_eq!(report.tests[0].test_file, "src/lib.rs");
        assert_eq!(report.tests[0].targets.len(), 1);
        assert!(report.tests[0].targets[0]
            .runner_args
            .ends_with(&["--lib".to_string()]));

        let discovered = no_mistakes_core::codebase::test_discovery::discover_tests(
            &root,
            &no_mistakes_core::config::v2::schema::NoMistakesConfig::default(),
            no_mistakes_core::codebase::test_discovery::TestRunner::Cargo,
        )
        .unwrap();
        assert!(!discovered.tests.contains(&root.join("src/lib.rs")));
    }

    let ordinary = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &fixture_root.join("cargo-inline-lib-target-ordinary"),
    );
    let report = generate_targets(&TargetsArgs {
        framework: TestFramework::Cargo,
        files: vec![PathBuf::from("src/lib.rs")],
        root: ordinary.clone(),
        config: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert_eq!(report.tests.len(), 1);
    assert!(report.tests[0].targets[0]
        .runner_args
        .ends_with(&["--lib".to_string()]));
    assert!(no_mistakes_core::codebase::test_discovery::discover_tests(
        &ordinary,
        &no_mistakes_core::config::v2::schema::NoMistakesConfig::default(),
        no_mistakes_core::codebase::test_discovery::TestRunner::Cargo,
    )
    .unwrap()
    .tests
    .is_empty());

    let disabled = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &fixture_root.join("cargo-inline-lib-target-disabled"),
    );
    let report = generate_targets(&TargetsArgs {
        framework: TestFramework::Cargo,
        files: vec![PathBuf::from("src/lib.rs")],
        root: disabled,
        config: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert_eq!(report.tests[0].targets, []);
    assert_eq!(report.warnings[0].r#type, "cargo-target-unresolved");

    let out_of_scope = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &fixture_root.join("cargo-target-ownership"),
    );
    let report = generate_targets(&TargetsArgs {
        framework: TestFramework::Cargo,
        files: vec![PathBuf::from("crates/custom/library/entry.rs")],
        root: out_of_scope.clone(),
        config: Some(out_of_scope.join(".no-mistakes-scoped.yml")),
        format: None,
        json: false,
    })
    .unwrap();
    assert_eq!(report.warnings[0].r#type, "unmatched-test");
}

#[test]
fn cargo_targets_resolve_explicit_binary_entries_without_discovering_them_as_tests() {
    let fixture_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan");
    for name in ["cargo-inline-bin-target", "cargo-inline-bin-target-clean"] {
        let root =
            no_mistakes_core::codebase::ts_resolver::normalize_path(&fixture_root.join(name));
        let report = generate_targets(&TargetsArgs {
            framework: TestFramework::Cargo,
            files: vec![PathBuf::from("src/main.rs")],
            root: root.clone(),
            config: None,
            format: None,
            json: false,
        })
        .unwrap();
        assert!(report.warnings.is_empty());
        assert_eq!(report.tests.len(), 1);
        assert_eq!(report.tests[0].test_file, "src/main.rs");
        assert_eq!(
            report.tests[0].targets[0].runner_args,
            [
                "--manifest-path",
                "Cargo.toml",
                "-p",
                "emberbin",
                "--bin",
                "emberbin"
            ]
        );

        let discovered = no_mistakes_core::codebase::test_discovery::discover_tests(
            &root,
            &no_mistakes_core::config::v2::schema::NoMistakesConfig::default(),
            no_mistakes_core::codebase::test_discovery::TestRunner::Cargo,
        )
        .unwrap();
        assert!(!discovered.tests.contains(&root.join("src/main.rs")));
    }

    let ordinary = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &fixture_root.join("cargo-inline-bin-target-ordinary"),
    );
    let report = generate_targets(&TargetsArgs {
        framework: TestFramework::Cargo,
        files: vec![PathBuf::from("src/main.rs")],
        root: ordinary.clone(),
        config: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert_eq!(report.tests.len(), 1);
    assert!(report.tests[0].targets[0]
        .runner_args
        .ends_with(&["--bin".to_string(), "emberbin-ordinary".to_string()]));
    assert!(no_mistakes_core::codebase::test_discovery::discover_tests(
        &ordinary,
        &no_mistakes_core::config::v2::schema::NoMistakesConfig::default(),
        no_mistakes_core::codebase::test_discovery::TestRunner::Cargo,
    )
    .unwrap()
    .tests
    .is_empty());

    let disabled = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &fixture_root.join("cargo-inline-bin-target-disabled"),
    );
    let report = generate_targets(&TargetsArgs {
        framework: TestFramework::Cargo,
        files: vec![PathBuf::from("src/main.rs")],
        root: disabled,
        config: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert_eq!(report.tests[0].targets, []);
    assert_eq!(report.warnings[0].r#type, "cargo-target-unresolved");
}

fn json_workspace_fixture() -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-config/vitest-workspace-json"),
    )
}

#[test]
fn vitest_projects_target_command_uses_workspace_flag() {
    let report = generate_targets(&TargetsArgs {
        framework: TestFramework::Vitest,
        files: vec![PathBuf::from("tests/unit.test.ts")],
        root: projects_fixture(),
        config: None,
        format: None,
        json: false,
    })
    .unwrap();
    let targets = &report.tests[0].targets;
    assert_eq!(targets.len(), 3);
    let target = targets
        .iter()
        .find(|target| target.project.as_deref() == Some("inline-object"))
        .unwrap();
    assert!(targets
        .iter()
        .any(|target| target.project.as_deref() == Some("nested-object")));
    assert!(targets.iter().any(|target| target.project.is_none()));
    assert!(target.workspace);
    assert_eq!(target.config.as_deref(), Some("vitest.projects.ts"));
    assert_eq!(
        target_command(target),
        [
            "vitest",
            "--workspace",
            "vitest.projects.ts",
            "--project",
            "inline-object",
            "tests/unit.test.ts",
        ]
    );
}

#[test]
fn vitest_json_project_object_name_uses_label_in_target_command() {
    let report = generate_targets(&TargetsArgs {
        framework: TestFramework::Vitest,
        files: vec![PathBuf::from("inline/inline.test.ts")],
        root: json_workspace_fixture(),
        config: None,
        format: None,
        json: false,
    })
    .unwrap();
    let target = report
        .tests
        .iter()
        .flat_map(|test| &test.targets)
        .find(|target| target.project.as_deref() == Some("json-inline"))
        .expect("object-form JSON project target");

    assert_eq!(target.project.as_deref(), Some("json-inline"));
    assert_eq!(
        target_command(target),
        [
            "vitest",
            "--workspace",
            "vitest.workspace.json",
            "--project",
            "json-inline",
            "inline/inline.test.ts",
        ]
    );
}

#[test]
fn cargo_targets_and_plan_warn_without_inventing_ambiguous_commands() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/cargo-target-ownership"),
    );
    let report = generate_targets(&TargetsArgs {
        framework: TestFramework::Cargo,
        files: vec![
            "crates/custom/library/tests.rs".into(),
            "crates/engine/src/tests.rs".into(),
            "crates/custom/harness/disabled.rs".into(),
            "orphan/tests/example.rs".into(),
        ],
        root,
        config: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert_eq!(report.tests.len(), 4);
    assert_eq!(report.warnings.len(), 3);
    assert!(report
        .warnings
        .iter()
        .all(|warning| warning.r#type == "cargo-target-unresolved"));
    let mut plan = TestPlan {
        selected_tests: report
            .tests
            .into_iter()
            .map(|row| no_mistakes_core::tests::SelectedTest {
                kind: None,
                native_scope: Default::default(),
                test_file: row.test_file,
                confidence: no_mistakes_core::tests::Confidence::High,
                reasons: Vec::new(),
                targets: row.targets,
            })
            .collect(),
        ..Default::default()
    };
    plan.finish(false, &[]);
    plan.finish(false, &[]);
    assert_eq!(
        plan.warnings.len(),
        3,
        "finishing again must not duplicate warnings"
    );
    assert_eq!(plan.execution_targets.len(), 1);
    assert!(plan.execution_targets[0]
        .runner_args
        .ends_with(&["--lib".into()]));
    assert!(commands_for_plan(&plan)
        .iter()
        .all(|command| command.contains("-p renamed-package --lib")));
}

fn discovery_fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(name)
        .canonicalize()
        .unwrap()
}

#[test]
fn standalone_config_discovery_counts_as_a_walk() {
    let root = discovery_fixture("shared-config-discovery");
    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    let _guard = no_mistakes_core::diagnostics::InvocationGuard::install(observer.clone());
    no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
    assert_eq!(observer.snapshot().work["discovery.roots"], 1);
}

#[test]
fn targets_share_discovery_without_skipping_tsconfig_or_python_support() {
    let root = discovery_fixture("shared-config-discovery");
    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    let _guard = no_mistakes_core::diagnostics::InvocationGuard::install(observer.clone());
    let report = generate_targets(&TargetsArgs {
        framework: TestFramework::Python,
        files: vec!["tests/helper.py".into(), "tests/test_total.py".into()],
        root: root.clone(),
        config: None,
        format: None,
        json: true,
    })
    .unwrap();
    assert_eq!(report.tests.len(), 1);
    assert_eq!(report.tests[0].test_file, "tests/test_total.py");
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].r#type, "unmatched-test");
    assert_eq!(report.warnings[0].file, "tests/helper.py");
    assert!(report.warnings[0].message.contains("holds no tests"));
    assert_eq!(
        observer.snapshot().work["discovery.roots"],
        1,
        "expected one shared directory walk"
    );
    let reads = observer.source_read_snapshot();
    for file in [".no-mistakes.yml", "tsconfig.json", "tests/helper.py"] {
        assert_eq!(reads[&root.join(file)], 1, "{file}");
    }
}

#[test]
fn impact_shares_discovery_without_skipping_intermediate_imports() {
    let root = discovery_fixture("shared-impact-discovery");
    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    let _guard = no_mistakes_core::diagnostics::InvocationGuard::install(observer.clone());
    let plan = crate::impact::generate_impact_plan(&no_mistakes_core::tests::ImpactArgs {
        entrypoints: vec!["total.ts".into()],
        entrypoint_symbols: Vec::new(),
        include_symbols: false,
        root: root.clone(),
        config: None,
        tsconfig: None,
        format: None,
        json: true,
    })
    .unwrap();
    assert_eq!(plan.selected_tests.len(), 1);
    assert_eq!(plan.selected_tests[0].test_file, "sum.test.ts");
    assert!(plan.warnings.is_empty());
    assert_eq!(
        observer.snapshot().work["discovery.roots"],
        1,
        "expected one shared directory walk"
    );
    let reads = observer.source_read_snapshot();
    for file in [".no-mistakes.yml", "bridge.ts"] {
        assert_eq!(reads[&root.join(file)], 1, "{file}");
    }
}

#[test]
fn playwright_nested_test_dir_matches_the_same_spec_with_a_dot_segment() {
    let spec = "cove/e2e/bay.spec.ts";
    for fixture in ["playwright-nested-dot", "playwright-nested-dot-clean"] {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan")
            .join(fixture)
            .canonicalize()
            .unwrap();
        let args = no_mistakes_core::tests::PlanArgs {
            framework: Some(TestFramework::Playwright),
            root: root.clone(),
            config: None,
            tsconfig: None,
            base: None,
            head: None,
            from_git_diff: None,
            changed_file: vec![spec.into()],
            changed_files: None,
            changes: None,
            diff: None,
            diff_stdin: false,
            diff_command: None,
            entrypoints: Vec::new(),
            entrypoint_symbols: Vec::new(),
            include_symbols: false,
            diff_content: None,
            environment: "pre-push".to_string(),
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
        };
        let plan = crate::plan::detailed_plan(&args).unwrap();
        assert_eq!(plan.selected_tests.len(), 1, "{fixture}: {plan:?}");
        assert_eq!(plan.selected_tests[0].test_file, spec);
        assert!(!plan.fallback_triggered);

        let report = generate_targets(&TargetsArgs {
            framework: TestFramework::Playwright,
            files: vec![spec.into()],
            root,
            config: None,
            format: None,
            json: true,
        })
        .unwrap();
        assert!(report.warnings.is_empty(), "{fixture}: {report:?}");
        assert_eq!(report.tests.len(), 1);
        assert_eq!(report.tests[0].targets, plan.selected_tests[0].targets);
        assert_eq!(
            report.tests[0].targets[0].config.as_deref(),
            Some("cove/playwright.config.ts")
        );
    }
}

#[test]
fn playwright_project_missing_warning_is_advisory_and_belongs_on_stderr() {
    let warning = TargetWarning {
        r#type: "playwright-project-missing".into(),
        message: "missing".into(),
        file: "playwright.config.ts".into(),
    };
    assert!(warning.advisory());
    let plan_warning = no_mistakes_core::tests::Warning {
        r#type: "playwright-project-missing".into(),
        message: "missing".into(),
        file: "playwright.config.ts".into(),
        line: None,
    };
    assert!(plan_warning.belongs_on_stderr());
}
