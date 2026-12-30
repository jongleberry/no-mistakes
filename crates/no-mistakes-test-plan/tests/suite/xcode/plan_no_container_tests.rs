use super::{fixture_root, plan_args};
use no_mistakes_core::codebase::swift::xcode::collect_xcode_packages;
use no_mistakes_core::codebase::ts_source::{discover_files_from_visible, VisiblePathSnapshot};
use no_mistakes_core::config::v2::schema::{XcodeConfig, XcodeContainerConfig};
use no_mistakes_core::swift_api;

#[test]
fn plan_without_container_path_infers_when_unambiguous_and_warns_otherwise() {
    let root = fixture_root("swift-xcode-plan-no-container");
    let report = swift_api::analyze_project(&root, None).expect("analyze no-container plan");
    assert!(report.warnings().is_empty(), "{:?}", report.warnings());

    let targets = report.test_targets("ios/Sources/Router.swift");
    assert_eq!(targets.len(), 1, "{targets:?}");
    assert_eq!(targets[0].target, "FastTests");
    assert_eq!(
        targets[0].command,
        "xcodebuild test -project 'ios/App.xcodeproj' -scheme 'App' -testPlan 'NoContainer' '-only-testing:FastTests'"
    );

    let plan =
        no_mistakes_core::tests::plan::generate_plan(&plan_args(&root, "ios/Sources/Router.swift"))
            .expect("generate plan for no-container inferred plan");
    assert_eq!(plan.selected_tests.len(), 1);
    assert_eq!(
        plan.selected_tests[0].test_file,
        "ios/Tests/FastTests.swift"
    );
    assert_eq!(
        plan.execution_targets[0].runner_args,
        vec![
            "-project",
            "ios/App.xcodeproj",
            "-scheme",
            "App",
            "-testPlan",
            "NoContainer",
            "-only-testing:FastTests/FastTests",
        ]
    );

    // Counterexample 1: multiple containers without explicit testPlan -> warn and keep all tests selected.
    let snapshot = VisiblePathSnapshot::new(&root);
    let visible = snapshot.paths_for(&root);
    let all_files = discover_files_from_visible(&root, &[], &visible);
    let multi = collect_xcode_packages(
        &root,
        &all_files,
        &XcodeConfig {
            projects: vec![
                XcodeContainerConfig {
                    path: "ios/App.xcodeproj".into(),
                    scheme: Some("App".into()),
                    test_plan: None,
                },
                XcodeContainerConfig {
                    path: "ios/Other.xcodeproj".into(),
                    scheme: Some("Other".into()),
                    test_plan: None,
                },
            ],
            workspaces: Vec::new(),
            test_plans: vec!["ios/NoContainer.xctestplan".into()],
        },
        None,
    );
    assert!(
        multi
            .diagnostics
            .iter()
            .any(|d| d.message.contains("has no `containerPath`")
                && d.message.contains("multiple Xcode containers")),
        "expected multi-container no-containerPath diagnostic: {:?}",
        multi.diagnostics
    );
    for pkg in &multi.packages {
        let binding = &pkg.xcode.as_ref().unwrap().bindings[0];
        assert!(!binding.excludes_unlisted_targets);
    }

    // Counterexample 2: single container, no target name matches -> warn and keep all tests selected.
    let unmatched = collect_xcode_packages(
        &root,
        &all_files,
        &XcodeConfig {
            projects: vec![XcodeContainerConfig {
                path: "ios/App.xcodeproj".into(),
                scheme: Some("App".into()),
                test_plan: None,
            }],
            workspaces: Vec::new(),
            test_plans: vec!["ios/UnmatchedNoContainer.xctestplan".into()],
        },
        None,
    );
    assert!(
        unmatched
            .diagnostics
            .iter()
            .any(|d| d.message.contains("has no `containerPath`")
                && d.message
                    .contains("matches no configured Xcode test target")),
        "expected unmatched no-containerPath diagnostic: {:?}",
        unmatched.diagnostics
    );
    let binding = &unmatched.packages[0].xcode.as_ref().unwrap().bindings[0];
    assert!(!binding.excludes_unlisted_targets);

    // Counterexample 3: inferred plan with an Unresolved containerPath entry alongside an Absent entry
    // must be treated as unknown (never inferred), keeping both FastTests and SlowTests selected.
    let mixed = collect_xcode_packages(
        &root,
        &all_files,
        &XcodeConfig {
            projects: vec![XcodeContainerConfig {
                path: "ios/App.xcodeproj".into(),
                scheme: Some("App".into()),
                test_plan: None,
            }],
            workspaces: Vec::new(),
            test_plans: vec!["ios/MixedUnresolved.xctestplan".into()],
        },
        None,
    );
    assert!(
        mixed
            .diagnostics
            .iter()
            .any(|d| d.message.contains("developer:App.xcodeproj")),
        "expected unresolved containerPath diagnostic: {:?}",
        mixed.diagnostics
    );
    let mixed_binding = &mixed.packages[0].xcode.as_ref().unwrap().bindings[0];
    assert!(
        !mixed_binding.excludes_unlisted_targets,
        "plan with unresolved entry must not be inferred through its absent entry"
    );
    assert!(!mixed_binding.is_test_target_disabled("SlowTests"));

    // Container Y left without a plan because container X names an absent-container plan
    // keeps its tests and warns to set testPlan.
    let shared = collect_xcode_packages(
        &root,
        &all_files,
        &XcodeConfig {
            projects: vec![
                XcodeContainerConfig {
                    path: "ios/App.xcodeproj".into(),
                    scheme: Some("App".into()),
                    test_plan: Some("ios/SharedNoContainer.xctestplan".into()),
                },
                XcodeContainerConfig {
                    path: "ios/Other.xcodeproj".into(),
                    scheme: Some("Other".into()),
                    test_plan: None,
                },
            ],
            workspaces: Vec::new(),
            test_plans: vec!["ios/SharedNoContainer.xctestplan".into()],
        },
        None,
    );
    assert!(
        shared
            .diagnostics
            .iter()
            .any(|d| d.path == root.join("ios/Other.xcodeproj")
                && d.message.contains("already bound by another container")
                && d.message.contains("set `testPlan`")),
        "expected warning on unbound Other.xcodeproj: {:?}",
        shared.diagnostics
    );

    // When every container already sets testPlan, an extra absent-container plan
    // does not emit a false "matches no configured Xcode test target" warning.
    let all_explicit = collect_xcode_packages(
        &root,
        &all_files,
        &XcodeConfig {
            projects: vec![XcodeContainerConfig {
                path: "ios/App.xcodeproj".into(),
                scheme: Some("App".into()),
                test_plan: Some("ios/OnlyFast.xctestplan".into()),
            }],
            workspaces: Vec::new(),
            test_plans: vec![
                "ios/OnlyFast.xctestplan".into(),
                "ios/NoContainer.xctestplan".into(),
            ],
        },
        None,
    );
    assert!(
        all_explicit.diagnostics.is_empty(),
        "extra plan must not warn when every container sets testPlan: {:?}",
        all_explicit.diagnostics
    );
}
