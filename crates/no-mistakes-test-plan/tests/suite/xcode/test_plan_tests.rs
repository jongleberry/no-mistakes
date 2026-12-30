use super::{fixture_root, plan_args};
use no_mistakes_core::codebase::swift::xcode::test_plan::parse_test_plan;
use no_mistakes_core::swift_api;

#[test]
fn plan_with_only_disabled_targets_excludes_unlisted_test_targets() {
    let root = fixture_root("swift-xcode-disabled-only-plan");
    let mut diags = Vec::new();
    let parsed = parse_test_plan(&root.join("ios/DisabledOnly.xctestplan"), None, &mut diags)
        .expect("parse disabled-only test plan");
    assert!(diags.is_empty(), "{diags:?}");
    assert_eq!(parsed.targets.len(), 1);
    assert!(!parsed.targets[0].enabled);

    let report = swift_api::analyze_project(&root, None).expect("analyze disabled-only plan");
    assert!(report.warnings().is_empty(), "{:?}", report.warnings());
    let targets = report.test_targets("ios/Sources/Router.swift");
    assert!(
        targets.is_empty(),
        "disabled and unlisted targets must both be excluded: {targets:?}"
    );

    let plan =
        no_mistakes_core::tests::plan::generate_plan(&plan_args(&root, "ios/Sources/Router.swift"))
            .expect("generate plan for disabled-only test plan");
    assert!(
        plan.selected_tests.is_empty(),
        "no tests should be selected when the plan enables none: {:?}",
        plan.selected_tests
    );
}

#[test]
fn empty_test_plan_target_name_emits_diagnostic_and_warning() {
    let root = fixture_root("swift-xcode-empty-plan-target");
    let mut diags = Vec::new();
    let parsed = parse_test_plan(&root.join("ios/BlankEntry.xctestplan"), None, &mut diags)
        .expect("parse empty-target test plan");
    assert_eq!(parsed.targets.len(), 1);
    assert_eq!(parsed.targets[0].name, "AppTests");
    assert!(
        diags
            .iter()
            .any(|diag| diag.message.contains("empty target name")),
        "expected empty target name diagnostic: {diags:?}"
    );

    let report = swift_api::analyze_project(&root, None).expect("analyze empty-target plan");
    assert!(
        report.warnings().iter().any(|w| {
            w.r#type == "swift-xcode-incomplete"
                && w.file.contains("BlankEntry.xctestplan")
                && w.message.contains("empty target name")
        }),
        "expected empty target name warning: {:?}",
        report.warnings()
    );
    let targets = report.test_targets("ios/Sources/Router.swift");
    assert_eq!(targets.len(), 1, "{targets:?}");
    assert_eq!(targets[0].target, "AppTests");

    let plan =
        no_mistakes_core::tests::plan::detailed_plan(&plan_args(&root, "ios/Sources/Router.swift"))
            .expect("generate plan for empty-target test plan");
    assert!(
        plan.warnings.iter().any(|w| {
            w.r#type == "swift-xcode-incomplete"
                && w.file.contains("BlankEntry.xctestplan")
                && w.message.contains("empty target name")
        }),
        "expected empty target name warning in test plan: {:?}",
        plan.warnings
    );
    let selected: Vec<&str> = plan
        .selected_tests
        .iter()
        .map(|entry| entry.test_file.as_str())
        .collect();
    assert_eq!(selected, vec!["ios/Tests/AppTests.swift"]);
}
