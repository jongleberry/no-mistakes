use super::collect_xcode_packages;
use super::tests::{fixture_root, plan_args};
use crate::codebase::ts_source::{discover_files_from_visible, VisiblePathSnapshot};
use crate::config::v2::schema::{XcodeConfig, XcodeContainerConfig};
use crate::swift_api;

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

    let plan = crate::tests::plan::generate_plan(&plan_args(&root, "ios/Sources/Router.swift"))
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
        assert!(!binding.has_test_plan);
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
    assert!(!binding.has_test_plan);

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
        !mixed_binding.has_test_plan,
        "plan with unresolved entry must not be inferred through its absent entry"
    );
    assert!(!mixed_binding.is_test_target_disabled("SlowTests"));
}
