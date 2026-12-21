use super::collect_xcode_packages;
use super::tests::fixture_root;
use crate::codebase::ts_source::{discover_files_from_visible, VisiblePathSnapshot};
use crate::config::v2::schema::{XcodeConfig, XcodeContainerConfig};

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
        beta_pkg.xcode.as_ref().unwrap().bindings[0].is_test_target_disabled("BetaTests"),
        "unresolved containerPath must not enable BetaTests in Beta.xcodeproj"
    );
}
