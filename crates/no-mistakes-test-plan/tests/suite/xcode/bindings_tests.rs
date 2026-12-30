use super::{fixture_root, plan_args};
use no_mistakes_core::codebase::swift::xcode::collect_xcode_packages;
use no_mistakes_core::codebase::ts_source::{discover_files_from_visible, VisiblePathSnapshot};
use no_mistakes_core::config::v2::load_v2_config_from_visible;
use no_mistakes_core::config::v2::schema::{XcodeConfig, XcodeContainerConfig};
use no_mistakes_core::swift_api;

#[test]
fn workspace_bound_test_plan_omits_targets_from_unlisted_project() {
    let root = fixture_root("swift-xcode-workspace-plan-omission");
    let report = swift_api::analyze_project(&root, None).expect("analyze omission fixture");
    assert!(report.warnings().is_empty(), "{:?}", report.warnings());

    let alpha_targets = report.test_targets("ios/AlphaSources/Alpha.swift");
    assert_eq!(alpha_targets.len(), 1, "{alpha_targets:?}");
    assert_eq!(alpha_targets[0].target, "AlphaTests");
    assert_eq!(alpha_targets[0].package, "ios/Suite.xcworkspace");

    let beta_targets = report.test_targets("ios/BetaSources/Beta.swift");
    assert!(
        beta_targets.is_empty(),
        "omitted BetaTests must not be returned: {beta_targets:?}"
    );

    let alpha_plan = no_mistakes_core::tests::plan::detailed_plan(&plan_args(
        &root,
        "ios/AlphaSources/Alpha.swift",
    ))
    .expect("generate alpha plan");
    assert_eq!(alpha_plan.selected_tests.len(), 1, "{alpha_plan:?}");
    assert_eq!(
        alpha_plan.selected_tests[0].test_file,
        "ios/AlphaTests/AlphaTests.swift"
    );

    let beta_plan = no_mistakes_core::tests::plan::detailed_plan(&plan_args(
        &root,
        "ios/BetaSources/Beta.swift",
    ))
    .expect("generate beta plan");
    assert!(
        beta_plan.selected_tests.is_empty(),
        "omitted BetaTests must not be planned: {:?}",
        beta_plan.selected_tests
    );

    let snapshot = VisiblePathSnapshot::new(&root);
    let visible = snapshot.paths_for(&root);
    let all_files = discover_files_from_visible(&root, &[], &visible);
    let unmatched = collect_xcode_packages(
        &root,
        &all_files,
        &XcodeConfig {
            projects: Vec::new(),
            workspaces: vec![XcodeContainerConfig {
                path: "ios/Suite.xcworkspace".into(),
                scheme: Some("Suite".into()),
                test_plan: Some("ios/Unmatched.xctestplan".into()),
            }],
            test_plans: vec!["ios/Unmatched.xctestplan".into()],
        },
        None,
    );
    assert!(
        unmatched
            .diagnostics
            .iter()
            .any(|d| d.message.contains("match no configured Xcode project")),
        "expected unmatched containerPath diagnostic: {:?}",
        unmatched.diagnostics
    );
    for pkg in &unmatched.packages {
        let binding = &pkg.xcode.as_ref().expect("origin").bindings[0];
        assert!(binding.is_test_target_disabled("AlphaTests"));
        assert!(binding.is_test_target_disabled("BetaTests"));
    }
}

#[test]
fn shared_project_across_two_workspaces_keeps_separate_bindings() {
    let root = fixture_root("swift-xcode-shared-project-workspaces");
    let snapshot = VisiblePathSnapshot::new(&root);
    let visible = snapshot.paths_for(&root);
    let config = load_v2_config_from_visible(&root, None, &visible).expect("load config");
    let all_files = discover_files_from_visible(&root, &[], &visible);
    let collected = collect_xcode_packages(&root, &all_files, &config.tests.swift.xcode, None);
    assert!(
        collected.diagnostics.is_empty(),
        "unexpected diagnostics: {:?}",
        collected.diagnostics
    );
    assert_eq!(collected.packages.len(), 1, "project must be parsed once");
    let bindings = &collected.packages[0]
        .xcode
        .as_ref()
        .expect("origin")
        .bindings;
    assert_eq!(bindings.len(), 2, "{bindings:?}");

    let report = swift_api::analyze_project(&root, None).expect("analyze shared workspace fixture");
    assert!(report.warnings().is_empty(), "{:?}", report.warnings());
    let targets = report.test_targets("ios/Sources/Core.swift");
    let commands: Vec<&str> = targets.iter().map(|t| t.command.as_str()).collect();
    assert_eq!(
        commands,
        vec![
            "xcodebuild test -workspace 'ios/Full.xcworkspace' -scheme 'FullScheme' '-only-testing:IntegrationTests'",
            "xcodebuild test -workspace 'ios/Fast.xcworkspace' -scheme 'FastScheme' -testPlan 'Fast' '-only-testing:UnitTests'",
            "xcodebuild test -workspace 'ios/Full.xcworkspace' -scheme 'FullScheme' '-only-testing:UnitTests'",
        ],
        "{targets:?}"
    );

    let plan =
        no_mistakes_core::tests::plan::detailed_plan(&plan_args(&root, "ios/Sources/Core.swift"))
            .expect("generate plan for shared project");
    let exec_args: Vec<&[String]> = plan
        .execution_targets
        .iter()
        .map(|t| t.runner_args.as_slice())
        .collect();
    assert_eq!(exec_args.len(), 3, "{exec_args:?}");
    assert!(exec_args.iter().any(|args| {
        args == &[
            "-workspace",
            "ios/Fast.xcworkspace",
            "-scheme",
            "FastScheme",
            "-testPlan",
            "Fast",
            "-only-testing:UnitTests/UnitTests",
        ]
    }));
    assert!(exec_args.iter().any(|args| {
        args == &[
            "-workspace",
            "ios/Full.xcworkspace",
            "-scheme",
            "FullScheme",
            "-only-testing:UnitTests/UnitTests",
        ]
    }));
    assert!(exec_args.iter().any(|args| {
        args == &[
            "-workspace",
            "ios/Full.xcworkspace",
            "-scheme",
            "FullScheme",
            "-only-testing:IntegrationTests/IntegrationTests",
        ]
    }));
}
