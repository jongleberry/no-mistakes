use super::{fixture_root, plan_args};
use no_mistakes_core::codebase::swift::xcode::collect_xcode_packages;
use no_mistakes_core::codebase::ts_source::{discover_files_from_visible, VisiblePathSnapshot};
use no_mistakes_core::config::v2::schema::{XcodeConfig, XcodeContainerConfig};
use no_mistakes_core::swift_api;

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

    let alpha_plan = no_mistakes_core::tests::plan::detailed_plan(&plan_args(
        &root,
        "ios/AlphaSources/Alpha.swift",
    ))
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
    let beta_plan = no_mistakes_core::tests::plan::detailed_plan(&plan_args(
        &root,
        "ios/BetaSources/Beta.swift",
    ))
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
        assert!(!binding.excludes_unlisted_targets);
        assert!(binding.test_plan.is_none());
        for target_name in pkg.targets.keys() {
            assert!(!binding.is_test_target_disabled(target_name));
        }
    }
}
