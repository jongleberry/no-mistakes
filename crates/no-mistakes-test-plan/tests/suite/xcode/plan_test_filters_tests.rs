use super::{fixture_root, plan_args};
use no_mistakes_core::codebase::swift::xcode::collect_xcode_packages;
use no_mistakes_core::codebase::ts_source::{discover_files_from_visible, VisiblePathSnapshot};
use no_mistakes_core::config::v2::schema::{XcodeConfig, XcodeContainerConfig};
use no_mistakes_core::swift_api;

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
    let billing_plan = no_mistakes_core::tests::plan::detailed_plan(&plan_args(
        &root,
        "ios/Tests/BillingTests.swift",
    ))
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
    let profile_plan = no_mistakes_core::tests::plan::detailed_plan(&plan_args(
        &root,
        "ios/Tests/ProfileTests.swift",
    ))
    .expect("generate profile plan");
    assert!(profile_plan.selected_tests.is_empty());

    // Swift Testing CheckoutSuite/pay() selected -> narrowed to pay().
    assert_eq!(
        report.test_targets("ios/Tests/CheckoutSuite.swift").len(),
        1
    );
    let checkout_plan = no_mistakes_core::tests::plan::detailed_plan(&plan_args(
        &root,
        "ios/Tests/CheckoutSuite.swift",
    ))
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
    let search_plan = no_mistakes_core::tests::plan::detailed_plan(&plan_args(
        &root,
        "ios/Tests/SearchTests.swift",
    ))
    .expect("generate search plan");
    assert!(search_plan.selected_tests.is_empty());

    // Counterexample: InheritedTests may inherit tests from CustomBaseTestCase -> stays selected.
    assert_eq!(
        report.test_targets("ios/Tests/InheritedTests.swift").len(),
        1
    );
    let inherited_plan = no_mistakes_core::tests::plan::detailed_plan(&plan_args(
        &root,
        "ios/Tests/InheritedTests.swift",
    ))
    .expect("generate inherited plan");
    assert_eq!(inherited_plan.selected_tests.len(), 1);

    // Module-level source change selects only the 3 runnable test files (omitting ProfileTests and SearchTests).
    let source_plan = no_mistakes_core::tests::plan::detailed_plan(&plan_args(
        &root,
        "ios/Sources/Billing.swift",
    ))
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

    // Counterexample: unmatched selectedTests/skippedTests entries report swift-xcode-incomplete
    // and keep all target tests selected.
    let facts = no_mistakes_core::codebase::swift::collect_swift_facts_with_config(
        &root,
        &all_files,
        &[],
        None,
        &XcodeConfig {
            projects: vec![XcodeContainerConfig {
                path: "ios/App.xcodeproj".into(),
                scheme: Some("App".into()),
                test_plan: Some("ios/UnmatchedFilter.xctestplan".into()),
            }],
            workspaces: Vec::new(),
            test_plans: vec!["ios/UnmatchedFilter.xctestplan".into()],
        },
        None,
    );
    assert!(
        facts
            .xcode_diagnostics
            .iter()
            .any(|d| d.message.contains("selectedTests") && d.message.contains("GhostTests")),
        "expected unmatched selectedTests diagnostic: {:?}",
        facts.xcode_diagnostics
    );
    assert!(
        facts
            .xcode_diagnostics
            .iter()
            .any(|d| d.message.contains("skippedTests")
                && d.message.contains("BillingTests/testGhost()")),
        "expected unmatched skippedTests diagnostic: {:?}",
        facts.xcode_diagnostics
    );
    let unmatched_binding = &facts.packages[0].xcode.as_ref().unwrap().bindings[0];
    let profile_path = root.join("ios/Tests/ProfileTests.swift");
    assert_ne!(
        no_mistakes_core::codebase::swift::xcode::evaluate_file_against_binding(
            unmatched_binding,
            "AppTests",
            facts.files.get(&profile_path),
        ),
        no_mistakes_core::codebase::swift::xcode::XcodeFileTestPlanMatch::AllExcluded,
        "unmatched selectedTests must keep ProfileTests selected"
    );
}
