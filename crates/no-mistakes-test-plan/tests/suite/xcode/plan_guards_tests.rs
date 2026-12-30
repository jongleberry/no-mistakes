use super::{fixture_root, plan_args};
use no_mistakes_core::codebase::swift::xcode::collect_xcode_packages;
use no_mistakes_core::codebase::ts_source::{discover_files_from_visible, VisiblePathSnapshot};
use no_mistakes_core::config::v2::load_v2_config_from_visible;
use no_mistakes_core::swift_api;

#[test]
fn unsupported_runnable_test_identifiers_block_narrowing_and_keep_files_selected() {
    let root = fixture_root("swift-xcode-plan-unsupported-ident");
    let report =
        swift_api::analyze_project(&root, None).expect("analyze unsupported ident fixture");
    assert!(report.warnings().is_empty(), "{:?}", report.warnings());

    // Both EmojiSuite (Swift Testing) and EmojiXCTests (XCTest) have an unrepresentable
    // runnable emoji test, so skipping the normal method must NOT exclude either file.
    assert_eq!(
        report.test_targets("ios/Tests/EmojiSuite.swift").len(),
        1,
        "EmojiSuite.swift must stay selected in swift test-targets"
    );
    assert_eq!(
        report.test_targets("ios/Tests/EmojiXCTests.swift").len(),
        1,
        "EmojiXCTests.swift must stay selected in swift test-targets"
    );

    let suite_plan = no_mistakes_core::tests::plan::generate_plan(&plan_args(
        &root,
        "ios/Tests/EmojiSuite.swift",
    ))
    .expect("generate EmojiSuite plan");
    assert_eq!(suite_plan.selected_tests.len(), 1);
    assert_eq!(
        suite_plan.selected_tests[0].native_scope.full_suite,
        Some(true)
    );
    assert_eq!(
        suite_plan.execution_targets[0].runner_args,
        vec![
            "-project",
            "ios/App.xcodeproj",
            "-scheme",
            "App",
            "-testPlan",
            "SkipNormal",
            "-only-testing:AppTests",
        ]
    );

    let xc_plan = no_mistakes_core::tests::plan::generate_plan(&plan_args(
        &root,
        "ios/Tests/EmojiXCTests.swift",
    ))
    .expect("generate EmojiXCTests plan");
    assert_eq!(xc_plan.selected_tests.len(), 1);
    assert_eq!(
        xc_plan.selected_tests[0].native_scope.full_suite,
        Some(true)
    );
    assert_eq!(
        xc_plan.execution_targets[0].runner_args,
        vec![
            "-project",
            "ios/App.xcodeproj",
            "-scheme",
            "App",
            "-testPlan",
            "SkipNormal",
            "-only-testing:AppTests",
        ]
    );
}

#[test]
fn shared_target_name_in_workspace_resolves_binding_per_owning_project() {
    let root = fixture_root("swift-xcode-shared-target-name");
    let snapshot = VisiblePathSnapshot::new(&root);
    let visible = snapshot.paths_for(&root);
    let config = load_v2_config_from_visible(&root, None, &visible).expect("load config");
    let all_files = discover_files_from_visible(&root, &[], &visible);
    let collected = collect_xcode_packages(&root, &all_files, &config.tests.swift.xcode, None);
    assert!(
        collected.diagnostics.is_empty(),
        "{:?}",
        collected.diagnostics
    );
    assert_eq!(collected.packages.len(), 2);

    let report = swift_api::analyze_project(&root, None).expect("analyze shared target fixture");
    assert!(report.warnings().is_empty(), "{:?}", report.warnings());

    let alpha_plan = no_mistakes_core::tests::plan::generate_plan(&plan_args(
        &root,
        "ios/AlphaTests/CaseTests.swift",
    ))
    .expect("generate Alpha CaseTests plan");
    assert_eq!(alpha_plan.selected_tests.len(), 1);
    assert_eq!(
        alpha_plan.execution_targets[0].runner_args,
        vec![
            "-workspace",
            "ios/Suite.xcworkspace",
            "-scheme",
            "Suite",
            "-testPlan",
            "Split",
            "-only-testing:SharedTests/CaseTests/testFast",
        ]
    );

    let beta_plan = no_mistakes_core::tests::plan::generate_plan(&plan_args(
        &root,
        "ios/BetaTests/CaseTests.swift",
    ))
    .expect("generate Beta CaseTests plan");
    assert_eq!(beta_plan.selected_tests.len(), 1);
    assert_eq!(
        beta_plan.execution_targets[0].runner_args,
        vec![
            "-workspace",
            "ios/Suite.xcworkspace",
            "-scheme",
            "Suite",
            "-testPlan",
            "Split",
            "-only-testing:SharedTests/CaseTests/testSlow",
        ]
    );
}

#[test]
fn blank_target_entry_never_excludes_unlisted_targets_explicit_or_inferred() {
    use no_mistakes_core::config::v2::schema::{XcodeConfig, XcodeContainerConfig};

    let root = fixture_root("swift-xcode-plan-no-container");
    let snapshot = VisiblePathSnapshot::new(&root);
    let visible = snapshot.paths_for(&root);
    let all_files = discover_files_from_visible(&root, &[], &visible);

    for explicit in [Some("ios/BlankEntry.xctestplan".into()), None] {
        let res = collect_xcode_packages(
            &root,
            &all_files,
            &XcodeConfig {
                projects: vec![XcodeContainerConfig {
                    path: "ios/App.xcodeproj".into(),
                    scheme: Some("App".into()),
                    test_plan: explicit,
                }],
                workspaces: Vec::new(),
                test_plans: vec!["ios/BlankEntry.xctestplan".into()],
            },
            None,
        );
        assert!(
            res.diagnostics
                .iter()
                .any(|d| d.message.contains("empty target name")),
            "expected blank target diagnostic: {:?}",
            res.diagnostics
        );
        let binding = &res.packages[0].xcode.as_ref().unwrap().bindings[0];
        assert!(
            !binding.is_test_target_disabled("SlowTests"),
            "plan with blank entry must not exclude unlisted SlowTests"
        );
    }

    // Clean twin: OnlyFast.xctestplan (no blank entry) cleanly excludes unlisted SlowTests.
    let clean = collect_xcode_packages(
        &root,
        &all_files,
        &XcodeConfig {
            projects: vec![XcodeContainerConfig {
                path: "ios/App.xcodeproj".into(),
                scheme: Some("App".into()),
                test_plan: Some("ios/OnlyFast.xctestplan".into()),
            }],
            workspaces: Vec::new(),
            test_plans: vec!["ios/OnlyFast.xctestplan".into()],
        },
        None,
    );
    assert!(clean.diagnostics.is_empty(), "{:?}", clean.diagnostics);
    assert!(
        clean.packages[0].xcode.as_ref().unwrap().bindings[0].is_test_target_disabled("SlowTests")
    );
}
