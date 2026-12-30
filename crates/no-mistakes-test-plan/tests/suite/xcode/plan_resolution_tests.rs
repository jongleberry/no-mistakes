use super::{fixture_root, plan_args};
use no_mistakes_core::codebase::swift::xcode::collect_xcode_packages;
use no_mistakes_core::codebase::ts_source::{discover_files_from_visible, VisiblePathSnapshot};
use no_mistakes_core::config::v2::schema::{XcodeConfig, XcodeContainerConfig};
use no_mistakes_core::swift_api;

#[test]
fn missing_container_test_plan_warns_and_unresolved_container_path_is_not_applied() {
    let root = fixture_root("swift-xcode-workspace-plan-omission");
    let snapshot = VisiblePathSnapshot::new(&root);
    let visible = snapshot.paths_for(&root);
    let all_files = discover_files_from_visible(&root, &[], &visible);

    let missing_name = collect_xcode_packages(
        &root,
        &all_files,
        &XcodeConfig {
            projects: Vec::new(),
            workspaces: vec![XcodeContainerConfig {
                path: "ios/Suite.xcworkspace".into(),
                scheme: Some("Suite".into()),
                test_plan: Some("MissingPlan".into()),
            }],
            test_plans: Vec::new(),
        },
        None,
    );
    assert!(
        missing_name
            .diagnostics
            .iter()
            .any(|d| d.message.contains("MissingPlan") && d.message.contains("does not match")),
        "expected missing testPlan diagnostic: {:?}",
        missing_name.diagnostics
    );

    let direct_path = collect_xcode_packages(
        &root,
        &all_files,
        &XcodeConfig {
            projects: Vec::new(),
            workspaces: vec![XcodeContainerConfig {
                path: "ios/Suite.xcworkspace".into(),
                scheme: Some("Suite".into()),
                test_plan: Some("ios/OnlyAlpha.xctestplan".into()),
            }],
            test_plans: Vec::new(),
        },
        None,
    );
    assert!(
        direct_path.diagnostics.is_empty(),
        "{:?}",
        direct_path.diagnostics
    );
    let beta_pkg = direct_path
        .packages
        .iter()
        .find(|p| p.targets.contains_key("BetaTests"))
        .expect("Beta project");
    assert!(beta_pkg.xcode.as_ref().unwrap().bindings[0].is_test_target_disabled("BetaTests"));

    let unsupported = collect_xcode_packages(
        &root,
        &all_files,
        &XcodeConfig {
            projects: Vec::new(),
            workspaces: vec![XcodeContainerConfig {
                path: "ios/Suite.xcworkspace".into(),
                scheme: Some("Suite".into()),
                test_plan: Some("ios/UnsupportedContainer.xctestplan".into()),
            }],
            test_plans: Vec::new(),
        },
        None,
    );
    assert!(
        unsupported
            .diagnostics
            .iter()
            .any(|d| d.message.contains("developer:Bad.xcodeproj")),
        "expected unsupported containerPath diagnostic: {:?}",
        unsupported.diagnostics
    );
    let alpha_pkg = unsupported
        .packages
        .iter()
        .find(|p| p.targets.contains_key("AlphaTests"))
        .expect("Alpha project");
    let beta_pkg = unsupported
        .packages
        .iter()
        .find(|p| p.targets.contains_key("BetaTests"))
        .expect("Beta project");
    assert!(!alpha_pkg.xcode.as_ref().unwrap().bindings[0].is_test_target_disabled("AlphaTests"));
    assert!(
        !beta_pkg.xcode.as_ref().unwrap().bindings[0].is_test_target_disabled("BetaTests"),
        "incomplete plan with unresolved containerPath must not exclude unlisted BetaTests"
    );
}

#[test]
fn subfolder_test_plan_resolves_container_prefix_for_explicit_and_inferred_plans() {
    let root = fixture_root("swift-xcode-plan-subfolder");
    let report = swift_api::analyze_project(&root, None).expect("analyze subfolder plan fixture");
    assert!(report.warnings().is_empty(), "{:?}", report.warnings());
    let targets = report.test_targets("ios/Sources/Core.swift");
    assert_eq!(targets.len(), 1, "{targets:?}");
    assert_eq!(targets[0].target, "EnabledTests");
    assert_eq!(
        targets[0].command,
        "xcodebuild test -project 'ios/App.xcodeproj' -scheme 'App' -testPlan 'App' '-only-testing:EnabledTests'"
    );

    let plan =
        no_mistakes_core::tests::plan::detailed_plan(&plan_args(&root, "ios/Sources/Core.swift"))
            .expect("generate explicit subfolder test plan");
    assert!(plan.warnings.is_empty(), "{:?}", plan.warnings);
    assert_eq!(plan.selected_tests.len(), 1, "{plan:?}");
    assert_eq!(
        plan.selected_tests[0].test_file,
        "ios/Tests/EnabledTests.swift"
    );
    assert_eq!(
        plan.execution_targets[0].runner_args,
        vec![
            "-project",
            "ios/App.xcodeproj",
            "-scheme",
            "App",
            "-testPlan",
            "App",
            "-only-testing:EnabledTests/EnabledTests",
        ]
    );

    let snapshot = VisiblePathSnapshot::new(&root);
    let visible = snapshot.paths_for(&root);
    let all_files = discover_files_from_visible(&root, &[], &visible);
    let inferred = collect_xcode_packages(
        &root,
        &all_files,
        &XcodeConfig {
            projects: vec![XcodeContainerConfig {
                path: "ios/App.xcodeproj".into(),
                scheme: Some("App".into()),
                test_plan: None,
            }],
            workspaces: Vec::new(),
            test_plans: vec!["ios/TestPlans/App.xctestplan".into()],
        },
        None,
    );
    assert!(
        inferred.diagnostics.is_empty(),
        "inferred subfolder plan must resolve cleanly: {:?}",
        inferred.diagnostics
    );
    let binding = &inferred.packages[0]
        .xcode
        .as_ref()
        .expect("origin")
        .bindings[0];
    assert_eq!(binding.test_plan.as_deref(), Some("App"));
    assert!(!binding.is_test_target_disabled("EnabledTests"));
    assert!(binding.is_test_target_disabled("DisabledTests"));
}
