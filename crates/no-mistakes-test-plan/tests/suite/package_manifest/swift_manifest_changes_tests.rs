use no_mistakes_core::test_support::{git_commit_all, git_init, materialize_saved_fixture};
use no_mistakes_core::tests::{PlanArgs, TestFramework};
use std::path::{Path, PathBuf};

pub(super) fn plan_args(
    root: &Path,
    changed: PathBuf,
    base: Option<&str>,
    fallback: bool,
) -> PlanArgs {
    PlanArgs {
        framework: Some(TestFramework::Swift),
        root: root.to_path_buf(),
        config: None,
        tsconfig: None,
        base: base.map(str::to_string),
        head: None,
        from_git_diff: None,
        changed_file: vec![changed],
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
        global_config_fallback: Some(fallback),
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

fn fixture() -> tempfile::TempDir {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-resolved-plan/fixture");
    materialize_saved_fixture(&source)
}

fn changed_plan(change: &str, target: &str, fallback: bool) -> no_mistakes_core::tests::TestPlan {
    changed_plan_in(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/swift-resolved-plan/fixture"),
        change,
        target,
        fallback,
    )
}

fn changed_plan_in(
    source: &Path,
    change: &str,
    target: &str,
    fallback: bool,
) -> no_mistakes_core::tests::TestPlan {
    let fixture = materialize_saved_fixture(source);
    let root = fixture.path().canonicalize().unwrap();
    git_init(&root);
    git_commit_all(&root, "base");
    std::fs::copy(root.join("changes").join(change), root.join(target)).unwrap();
    no_mistakes_test_plan::plan::detailed_plan(&plan_args(
        &root,
        root.join(target),
        Some("HEAD"),
        fallback,
    ))
    .unwrap()
}

pub(super) fn dependency_group(plan: &no_mistakes_core::tests::TestPlan) -> &[String] {
    &plan
        .groups
        .iter()
        .find(|group| group.r#type == "dependencies")
        .expect("dependencies group must be reported")
        .selected
}

#[test]
fn external_package_version_seeds_core_and_downstream_local_packages_before_sample() {
    let plan = changed_plan(
        "core-manifest-external.swift",
        "swift-clients/core/Package.swift",
        false,
    );
    assert!(!plan.fallback_triggered, "{plan:#?}");
    assert_eq!(
        dependency_group(&plan),
        [
            "swift-clients/android/Tests/AndroidTests/AndroidTests.swift",
            "swift-clients/core/Tests/CoreTests/CoreTests.swift",
            "swift-clients/ui/Tests/UITests/UITests.swift",
        ]
    );
    for selected in dependency_group(&plan) {
        let test = plan
            .selected_tests
            .iter()
            .find(|test| &test.test_file == selected)
            .expect("dependency selection must retain its causal test");
        assert!(test.reasons.iter().any(|reason| {
            reason.changed_file == "swift-clients/core/Package.swift"
                && reason
                    .via
                    .iter()
                    .any(|via| via == "swift package dependency")
        }));
    }
}

#[test]
fn local_package_product_binding_seeds_only_android() {
    let plan = changed_plan(
        "android-manifest-local.swift",
        "swift-clients/android/Package.swift",
        false,
    );
    assert!(!plan.fallback_triggered, "{plan:#?}");
    assert_eq!(
        dependency_group(&plan),
        ["swift-clients/android/Tests/AndroidTests/AndroidTests.swift"]
    );
}

#[test]
fn mixed_manifest_stays_broad() {
    let plan = changed_plan(
        "core-manifest-mixed.swift",
        "swift-clients/core/Package.swift",
        false,
    );
    assert!(!plan.fallback_triggered, "{plan:#?}");
    assert!(plan
        .selected_tests
        .iter()
        .any(|test| test.reasons.iter().any(|reason| {
            reason.changed_file == "swift-clients/core/Package.swift"
                && reason
                    .via
                    .first()
                    .is_some_and(|via| via == "swift package dependency")
        })));
}

#[test]
fn formatting_only_manifest_has_no_causal_dependency_selection() {
    let plan = changed_plan(
        "core-manifest-formatting.swift",
        "swift-clients/core/Package.swift",
        false,
    );
    assert!(!plan.fallback_triggered, "{plan:#?}");
    assert!(dependency_group(&plan).is_empty(), "{plan:#?}");
}

#[test]
fn unsupported_dynamic_keeps_causal_selection_and_missing_baseline_honors_fallback() {
    for fallback in [false, true] {
        let unsupported = changed_plan(
            "core-manifest-dynamic.swift",
            "swift-clients/core/Package.swift",
            fallback,
        );
        assert_eq!(unsupported.fallback_triggered, fallback, "{unsupported:#?}");
        if !fallback {
            // A test plan prefers one test too many: the unreadable declaration
            // keeps the graph closure of the manifest, the same tests a proven
            // dependency-only change of this manifest selects.
            assert_eq!(
                dependency_group(&unsupported),
                [
                    "swift-clients/android/Tests/AndroidTests/AndroidTests.swift",
                    "swift-clients/core/Tests/CoreTests/CoreTests.swift",
                    "swift-clients/ui/Tests/UITests/UITests.swift",
                ],
                "{unsupported:#?}"
            );
        }
        assert!(unsupported
            .warnings
            .iter()
            .any(|warning| warning.r#type == "swift-manifest-unsupported-dynamic"));

        let fixture = fixture();
        let root = fixture.path().canonicalize().unwrap();
        git_init(&root);
        git_commit_all(&root, "base");
        let missing = no_mistakes_test_plan::plan::detailed_plan(&plan_args(
            &root,
            root.join("swift-clients/core/Package.swift"),
            None,
            fallback,
        ))
        .unwrap();
        assert_eq!(missing.fallback_triggered, fallback, "{missing:#?}");
        if !fallback {
            assert_eq!(
                dependency_group(&missing),
                [
                    "swift-clients/android/Tests/AndroidTests/AndroidTests.swift",
                    "swift-clients/core/Tests/CoreTests/CoreTests.swift",
                    "swift-clients/ui/Tests/UITests/UITests.swift",
                ],
                "{missing:#?}"
            );
        }
        assert!(missing
            .warnings
            .iter()
            .any(|warning| warning.r#type == "swift-manifest-no-baseline"));
    }
}

#[test]
fn computed_dependency_name_warns_and_keeps_the_same_tests_in_each_form() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-computed-name/fixture");
    let plans: Vec<_> = [
        "store-dep-computed-first.swift",
        "store-dep-computed-last.swift",
        "store-dep-interpolated.swift",
    ]
    .into_iter()
    .map(|change| changed_plan_in(&source, change, "shop/Package.swift", false))
    .collect();
    for plan in &plans {
        assert!(!plan.fallback_triggered, "{plan:#?}");
        assert!(
            plan.warnings
                .iter()
                .any(|warning| warning.r#type == "swift-manifest-unsupported-dynamic"),
            "{plan:#?}"
        );
        assert!(
            plan.warnings.iter().any(|warning| {
                warning.r#type == "swift-manifest-incomplete" && warning.line == Some(11)
            }),
            "{plan:#?}"
        );
        assert_eq!(
            dependency_group(plan),
            ["shop/Tests/StoreTests/ShelfTests.swift"],
            "{plan:#?}"
        );
    }
    let selected: Vec<_> = plans
        .iter()
        .map(|plan| {
            plan.selected_tests
                .iter()
                .map(|test| test.test_file.as_str())
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(
        selected.iter().all(|tests| *tests == selected[0]),
        "{plans:#?}"
    );
    let warnings: Vec<_> = plans
        .iter()
        .map(|plan| {
            plan.warnings
                .iter()
                .map(|warning| (warning.r#type.as_str(), warning.line))
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(
        warnings.iter().all(|types| *types == warnings[0]),
        "{plans:#?}"
    );
}

#[test]
fn swift_plan_names_missing_and_incompatible_packages_and_keeps_valid_tests() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-missing-package/fixture");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let changed = root.join("garden/Sources/Garden/Seed.swift");
    let plan = no_mistakes_test_plan::plan::detailed_plan(&plan_args(&root, changed, None, false))
        .unwrap();
    let missing: Vec<_> = plan
        .warnings
        .iter()
        .filter(|warning| warning.r#type == "swift-manifest-incomplete")
        .map(|warning| warning.file.as_str())
        .collect();
    assert_eq!(missing, ["pond", "shed"]);
    assert_eq!(
        dependency_group(&plan),
        ["garden/Tests/GardenTests/SeedTests.swift"]
    );
}

#[test]
fn nested_version_requirements_are_static_and_keep_trigger_selection() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-versioned-plan/fixture");
    for change in [
        "core-version-bump.swift",
        "core-major-bump.swift",
        "core-commented-dependency.swift",
        "core-prerelease.swift",
    ] {
        let plan = changed_plan_in(&source, change, "swift-clients/core/Package.swift", false);
        assert!(!plan.fallback_triggered, "{change}: {plan:#?}");
        assert!(
            !plan
                .warnings
                .iter()
                .any(|warning| warning.r#type == "swift-manifest-unsupported-dynamic"),
            "{change}: {plan:#?}"
        );
        // A dependency-only change seeds the manifest's closure; scratch is
        // unrelated and stays unselected.
        assert_eq!(
            dependency_group(&plan),
            [
                "swift-clients/core/Tests/CoreTests/CoreTests.swift",
                "swift-clients/ui/Tests/UITests/UITests.swift",
            ],
            "{change}: {plan:#?}"
        );
    }
    let structural = changed_plan_in(
        &source,
        "core-platforms-edit.swift",
        "swift-clients/core/Package.swift",
        false,
    );
    // A structural change is not handled by manifest analysis, so it stays in
    // the changed files and the configured fullSuiteTriggers pattern selects
    // the whole suite, reported through the fallback fields.
    assert!(structural.fallback_triggered, "{structural:#?}");
    assert!(
        !structural
            .warnings
            .iter()
            .any(|warning| warning.r#type == "swift-manifest-unsupported-dynamic"),
        "{structural:#?}"
    );
    for test in [
        "swift-clients/core/Tests/CoreTests/CoreTests.swift",
        "swift-clients/scratch/Tests/ScratchTests/ScratchTests.swift",
        "swift-clients/ui/Tests/UITests/UITests.swift",
    ] {
        assert!(
            structural
                .selected_tests
                .iter()
                .any(|selected| selected.test_file == test),
            "{test} missing: {structural:#?}"
        );
    }
}

#[test]
fn computed_declarations_keep_the_full_suite_trigger() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-versioned-plan/fixture");
    for change in [
        "core-platforms-computed-dep.swift",
        "core-platforms-computed-path.swift",
        "core-computed-package-name.swift",
        "core-computed-branch.swift",
        "core-computed-requirements.swift",
    ] {
        let plan = changed_plan_in(&source, change, "swift-clients/core/Package.swift", false);
        assert!(plan.fallback_triggered, "{change}: {plan:#?}");
        assert!(
            plan.warnings
                .iter()
                .any(|warning| warning.r#type == "swift-manifest-unsupported-dynamic"),
            "{change}: {plan:#?}"
        );
        for test in [
            "swift-clients/core/Tests/CoreTests/CoreTests.swift",
            "swift-clients/scratch/Tests/ScratchTests/ScratchTests.swift",
            "swift-clients/ui/Tests/UITests/UITests.swift",
        ] {
            assert!(
                plan.selected_tests
                    .iter()
                    .any(|selected| selected.test_file == test),
                "{change}: {test} missing: {plan:#?}"
            );
        }
    }
}

#[test]
fn missing_swift_baseline_keeps_only_explicit_manifest_triggers() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-manifest-trigger")
        .canonicalize()
        .unwrap();
    for (package, triggered) in [("ink", true), ("paper", false)] {
        let changed = root.join(package).join("Package.swift");
        let plan =
            no_mistakes_test_plan::plan::detailed_plan(&plan_args(&root, changed, None, false))
                .unwrap();
        assert_eq!(plan.fallback_triggered, triggered, "{plan:#?}");
        assert!(plan
            .warnings
            .iter()
            .any(|warning| warning.r#type == "swift-manifest-no-baseline"));
        if triggered {
            assert!(plan
                .fallback_reason
                .as_deref()
                .unwrap()
                .contains("toolchain"));
            assert_eq!(
                plan.selected_tests
                    .iter()
                    .map(|test| test.test_file.as_str())
                    .collect::<Vec<_>>(),
                [
                    "ink/Tests/InkTests/InkTests.swift",
                    "paper/Tests/PaperTests/PaperTests.swift"
                ]
            );
        } else {
            assert_eq!(
                plan.selected_tests
                    .iter()
                    .map(|test| test.test_file.as_str())
                    .collect::<Vec<_>>(),
                ["paper/Tests/PaperTests/PaperTests.swift"]
            );
        }
    }
}

#[test]
fn missing_swift_baseline_keeps_triggers_for_unreadable_base_and_diff_only() {
    let fixture = materialize_saved_fixture(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/swift-manifest-trigger"),
    );
    let root = fixture.path().canonicalize().unwrap();
    git_init(&root);
    git_commit_all(&root, "base");
    for (base, expected) in [("absent", "Could not read"), ("HEAD", "Provide `--head`")] {
        let mut args = plan_args(&root, root.join("ink/Package.swift"), Some(base), false);
        if base == "HEAD" {
            args.changed_file.clear();
            args.diff = Some(root.join("settings.diff"));
        }
        let plan = no_mistakes_test_plan::plan::detailed_plan(&args).unwrap();
        assert!(plan.fallback_triggered, "{plan:#?}");
        assert!(
            plan.warnings.iter().any(|warning| {
                warning.r#type == "swift-manifest-no-baseline" && warning.message.contains(expected)
            }),
            "{plan:#?}"
        );
    }
}
