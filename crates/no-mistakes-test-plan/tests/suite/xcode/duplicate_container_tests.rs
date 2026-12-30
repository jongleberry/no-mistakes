use super::{fixture_root, plan_args};
use no_mistakes_core::codebase::swift::xcode::collect_xcode_packages;
use no_mistakes_core::codebase::ts_source::{discover_files_from_visible, VisiblePathSnapshot};
use no_mistakes_core::config::v2::load_v2_config_from_visible;
use no_mistakes_core::swift_api;

#[test]
fn duplicate_container_with_fast_and_slow_plans_emits_each_enabled_binding() {
    let root = fixture_root("swift-xcode-duplicate-container-plans");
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
    assert_eq!(collected.packages.len(), 1);
    assert_eq!(
        collected.packages[0].xcode.as_ref().unwrap().bindings.len(),
        2
    );

    let report = swift_api::analyze_project(&root, None).expect("analyze duplicate plans fixture");
    assert!(report.warnings().is_empty(), "{:?}", report.warnings());
    let targets = report.test_targets("ios/Sources/Core.swift");
    let commands: Vec<&str> = targets.iter().map(|t| t.command.as_str()).collect();
    assert_eq!(
        commands,
        vec![
            "xcodebuild test -project 'ios/App.xcodeproj' -scheme 'FastScheme' -testPlan 'Fast' '-only-testing:BothTests'",
            "xcodebuild test -project 'ios/App.xcodeproj' -scheme 'SlowScheme' -testPlan 'Slow' '-only-testing:BothTests'",
            "xcodebuild test -project 'ios/App.xcodeproj' -scheme 'SlowScheme' -testPlan 'Slow' '-only-testing:SlowOnlyTests'",
        ],
        "{targets:?}"
    );

    let plan =
        no_mistakes_core::tests::plan::detailed_plan(&plan_args(&root, "ios/Sources/Core.swift"))
            .expect("generate plan for duplicate container");
    assert!(plan.warnings.is_empty(), "{:?}", plan.warnings);
    let selected_files: Vec<&str> = plan
        .selected_tests
        .iter()
        .map(|entry| entry.test_file.as_str())
        .collect();
    assert_eq!(
        selected_files,
        vec!["ios/Tests/BothTests.swift", "ios/Tests/SlowOnlyTests.swift",]
    );

    let exec_args: Vec<&[String]> = plan
        .execution_targets
        .iter()
        .map(|t| t.runner_args.as_slice())
        .collect();
    assert_eq!(exec_args.len(), 3, "{exec_args:?}");
    assert!(exec_args.iter().any(|args| {
        args == &[
            "-project",
            "ios/App.xcodeproj",
            "-scheme",
            "FastScheme",
            "-testPlan",
            "Fast",
            "-only-testing:BothTests/BothTests",
        ]
    }));
    assert!(exec_args.iter().any(|args| {
        args == &[
            "-project",
            "ios/App.xcodeproj",
            "-scheme",
            "SlowScheme",
            "-testPlan",
            "Slow",
            "-only-testing:BothTests/BothTests",
        ]
    }));
    assert!(exec_args.iter().any(|args| {
        args == &[
            "-project",
            "ios/App.xcodeproj",
            "-scheme",
            "SlowScheme",
            "-testPlan",
            "Slow",
            "-only-testing:SlowOnlyTests/SlowOnlyTests",
        ]
    }));

    let discovered = no_mistakes_core::codebase::test_discovery::discover_tests(
        &root,
        &config,
        no_mistakes_core::codebase::test_discovery::TestRunner::Swift,
    )
    .expect("discover tests");
    let both_targets = discovered
        .targets_by_path
        .get(&root.join("ios/Tests/BothTests.swift"))
        .expect("BothTests targets");
    assert_eq!(both_targets.len(), 2, "{both_targets:?}");
    let slow_targets = discovered
        .targets_by_path
        .get(&root.join("ios/Tests/SlowOnlyTests.swift"))
        .expect("SlowOnlyTests targets");
    assert_eq!(slow_targets.len(), 1, "{slow_targets:?}");
    assert!(slow_targets[0].runner_args.contains(&"Slow".to_string()));
    assert!(!discovered
        .targets_by_path
        .contains_key(&root.join("ios/Tests/DisabledTests.swift")));
}
