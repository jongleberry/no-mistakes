use super::collect_xcode_packages;
use super::tests::{fixture_root, plan_args};
use crate::codebase::ts_source::{discover_files_from_visible, VisiblePathSnapshot};
use crate::config::v2::schema::{XcodeConfig, XcodeContainerConfig};
use crate::swift_api;

#[test]
fn workspace_plan_is_inferred_once_for_all_members_and_never_guesses_on_ambiguity() {
    let root = fixture_root("swift-xcode-workspace-inferred-plan");
    let report = swift_api::analyze_project(&root, None).expect("analyze inferred workspace plan");
    assert!(report.warnings().is_empty(), "{:?}", report.warnings());

    let alpha_targets = report.test_targets("ios/AlphaSources/Alpha.swift");
    assert_eq!(alpha_targets.len(), 1, "{alpha_targets:?}");
    assert_eq!(alpha_targets[0].target, "AlphaTests");
    assert_eq!(
        alpha_targets[0].command,
        "xcodebuild test -workspace 'ios/Suite.xcworkspace' -scheme 'Suite' -testPlan 'OnlyAlpha' '-only-testing:AlphaTests'"
    );
    assert!(
        report.test_targets("ios/BetaSources/Beta.swift").is_empty(),
        "inferred workspace plan must exclude unlisted BetaTests just like explicit testPlan"
    );

    let alpha_plan =
        crate::tests::plan::generate_plan(&plan_args(&root, "ios/AlphaSources/Alpha.swift"))
            .expect("generate alpha plan");
    assert_eq!(alpha_plan.selected_tests.len(), 1, "{alpha_plan:?}");
    assert_eq!(
        alpha_plan.execution_targets[0].runner_args,
        vec![
            "-workspace",
            "ios/Suite.xcworkspace",
            "-scheme",
            "Suite",
            "-testPlan",
            "OnlyAlpha",
            "-only-testing:AlphaTests/AlphaTests",
        ]
    );
    let beta_plan =
        crate::tests::plan::generate_plan(&plan_args(&root, "ios/BetaSources/Beta.swift"))
            .expect("generate beta plan");
    assert!(
        beta_plan.selected_tests.is_empty(),
        "inferred workspace plan must exclude BetaTests: {:?}",
        beta_plan.selected_tests
    );

    // Counterexample: two configured plans match different members of the same workspace.
    // Never guess; emit a diagnostic and keep both AlphaTests and BetaTests selected.
    let snapshot = VisiblePathSnapshot::new(&root);
    let visible = snapshot.paths_for(&root);
    let all_files = discover_files_from_visible(&root, &[], &visible);
    let ambiguous = collect_xcode_packages(
        &root,
        &all_files,
        &XcodeConfig {
            projects: Vec::new(),
            workspaces: vec![XcodeContainerConfig {
                path: "ios/Suite.xcworkspace".into(),
                scheme: Some("Suite".into()),
                test_plan: None,
            }],
            test_plans: vec![
                "ios/OnlyAlpha.xctestplan".into(),
                "ios/OnlyBeta.xctestplan".into(),
            ],
        },
        None,
    );
    assert!(
        ambiguous.diagnostics.iter().any(|d| d
            .message
            .contains("Multiple configured `.xctestplan` files")
            && d.message.contains("OnlyAlpha")
            && d.message.contains("OnlyBeta")),
        "expected workspace ambiguity diagnostic: {:?}",
        ambiguous.diagnostics
    );
    for pkg in &ambiguous.packages {
        let binding = &pkg.xcode.as_ref().expect("origin").bindings[0];
        assert!(!binding.has_test_plan);
        assert!(binding.test_plan.is_none());
        for target_name in pkg.targets.keys() {
            assert!(!binding.is_test_target_disabled(target_name));
        }
    }
}

#[test]
fn test_plan_selected_and_skipped_tests_filter_classes_and_methods() {
    let root = fixture_root("swift-xcode-plan-test-filters");
    let report = swift_api::analyze_project(&root, None).expect("analyze filtered test plan");
    assert!(report.warnings().is_empty(), "{:?}", report.warnings());

    // BillingTests selected, testRefund skipped -> testCharge remains.
    assert_eq!(
        report.test_targets("ios/Tests/BillingTests.swift").len(),
        1,
        "BillingTests still has runnable testCharge"
    );
    let billing_plan =
        crate::tests::plan::generate_plan(&plan_args(&root, "ios/Tests/BillingTests.swift"))
            .expect("generate billing plan");
    assert_eq!(billing_plan.selected_tests.len(), 1);
    assert_eq!(
        billing_plan.execution_targets[0].runner_args,
        vec![
            "-project",
            "ios/App.xcodeproj",
            "-scheme",
            "App",
            "-testPlan",
            "Filtered",
            "-only-testing:AppTests/BillingTests/testCharge",
        ]
    );

    // ProfileTests not in selectedTests -> excluded from both queries.
    assert!(report
        .test_targets("ios/Tests/ProfileTests.swift")
        .is_empty());
    let profile_plan =
        crate::tests::plan::generate_plan(&plan_args(&root, "ios/Tests/ProfileTests.swift"))
            .expect("generate profile plan");
    assert!(profile_plan.selected_tests.is_empty());

    // Swift Testing CheckoutSuite/pay() selected -> narrowed to pay().
    assert_eq!(
        report.test_targets("ios/Tests/CheckoutSuite.swift").len(),
        1
    );
    let checkout_plan =
        crate::tests::plan::generate_plan(&plan_args(&root, "ios/Tests/CheckoutSuite.swift"))
            .expect("generate checkout plan");
    assert_eq!(
        checkout_plan.execution_targets[0].runner_args,
        vec![
            "-project",
            "ios/App.xcodeproj",
            "-scheme",
            "App",
            "-testPlan",
            "Filtered",
            "-only-testing:AppTests/CheckoutSuite/pay()",
        ]
    );

    // SearchTests/testQuery() in both selectedTests and skippedTests -> skipped wins.
    assert!(report
        .test_targets("ios/Tests/SearchTests.swift")
        .is_empty());
    let search_plan =
        crate::tests::plan::generate_plan(&plan_args(&root, "ios/Tests/SearchTests.swift"))
            .expect("generate search plan");
    assert!(search_plan.selected_tests.is_empty());

    // Counterexample: InheritedTests may inherit tests from CustomBaseTestCase -> stays selected.
    assert_eq!(
        report.test_targets("ios/Tests/InheritedTests.swift").len(),
        1
    );
    let inherited_plan =
        crate::tests::plan::generate_plan(&plan_args(&root, "ios/Tests/InheritedTests.swift"))
            .expect("generate inherited plan");
    assert_eq!(inherited_plan.selected_tests.len(), 1);

    // Module-level source change selects only the 3 runnable test files (omitting ProfileTests and SearchTests).
    let source_plan =
        crate::tests::plan::generate_plan(&plan_args(&root, "ios/Sources/Billing.swift"))
            .expect("generate module source plan");
    let source_files: Vec<&str> = source_plan
        .selected_tests
        .iter()
        .map(|t| t.test_file.as_str())
        .collect();
    assert_eq!(
        source_files,
        vec![
            "ios/Tests/BillingTests.swift",
            "ios/Tests/CheckoutSuite.swift",
            "ios/Tests/InheritedTests.swift",
        ]
    );

    // Counterexample: malformed selectedTests entry emits swift-xcode-incomplete and keeps tests selected.
    let snapshot = VisiblePathSnapshot::new(&root);
    let visible = snapshot.paths_for(&root);
    let all_files = discover_files_from_visible(&root, &[], &visible);
    let malformed = collect_xcode_packages(
        &root,
        &all_files,
        &XcodeConfig {
            projects: vec![XcodeContainerConfig {
                path: "ios/App.xcodeproj".into(),
                scheme: Some("App".into()),
                test_plan: Some("ios/MalformedFilter.xctestplan".into()),
            }],
            workspaces: Vec::new(),
            test_plans: vec!["ios/MalformedFilter.xctestplan".into()],
        },
        None,
    );
    assert!(
        malformed.diagnostics.iter().any(|d| d
            .message
            .contains("Unsupported `.xctestplan` `selectedTests` entry")),
        "expected malformed filter diagnostic: {:?}",
        malformed.diagnostics
    );
    let binding = &malformed.packages[0].xcode.as_ref().unwrap().bindings[0];
    assert!(
        binding
            .target_filters
            .get("AppTests")
            .is_none_or(|f| f.selected.is_none()),
        "malformed selectedTests must not exclude any tests"
    );
}

#[test]
fn malformed_and_unreadable_shared_schemes_report_swift_xcode_incomplete() {
    let root = fixture_root("swift-xcode-malformed-scheme");
    let report = swift_api::analyze_project(&root, None).expect("analyze malformed scheme fixture");
    assert!(
        report.warnings().iter().any(|w| {
            w.r#type == "swift-xcode-incomplete"
                && w.file == "ios/App.xcodeproj/xcshareddata/xcschemes/App.xcscheme"
                && w.message.contains("Malformed shared scheme")
        }),
        "expected malformed scheme warning: {:?}",
        report.warnings()
    );
    // Tests remain selected even when the scheme XML is malformed.
    assert_eq!(report.test_targets("ios/Sources/Engine.swift").len(), 1);

    let plan = crate::tests::plan::generate_plan(&plan_args(&root, "ios/Sources/Engine.swift"))
        .expect("generate plan for malformed scheme");
    assert_eq!(plan.selected_tests.len(), 1);
    assert!(plan.warnings.iter().any(|w| {
        w.r#type == "swift-xcode-incomplete"
            && w.file == "ios/App.xcodeproj/xcshareddata/xcschemes/App.xcscheme"
    }));

    // Unreadable scheme path (present in file list, cannot be read) also warns and keeps tests selected.
    let snapshot = VisiblePathSnapshot::new(&root);
    let visible = snapshot.paths_for(&root);
    let mut all_files = discover_files_from_visible(&root, &[], &visible);
    let missing_scheme = root.join("ios/App.xcodeproj/xcshareddata/xcschemes/Unreadable.xcscheme");
    all_files.push(missing_scheme.clone());
    let unreadable = collect_xcode_packages(
        &root,
        &all_files,
        &XcodeConfig {
            projects: vec![XcodeContainerConfig {
                path: "ios/App.xcodeproj".into(),
                scheme: Some("Unreadable".into()),
                test_plan: None,
            }],
            workspaces: Vec::new(),
            test_plans: Vec::new(),
        },
        None,
    );
    assert!(
        unreadable.diagnostics.iter().any(|d| {
            d.path == missing_scheme && d.message.contains("Cannot read shared scheme `Unreadable`")
        }),
        "expected unreadable scheme diagnostic: {:?}",
        unreadable.diagnostics
    );
}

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
}
