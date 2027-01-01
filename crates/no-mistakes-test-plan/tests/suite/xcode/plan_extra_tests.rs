use super::{fixture_root, plan_args};
use no_mistakes_test_plan::plan::detailed_plan;

#[test]
fn test_plan_emits_xcodebuild_targets_and_warnings() {
    let root = fixture_root("swift-xcode-project");
    let plan = detailed_plan(&plan_args(
        &root,
        "Packages/AcmeKit/Sources/AcmeKit/Formatter.swift",
    ))
    .expect("generate xcode test plan");

    assert_eq!(plan.selected_tests.len(), 1, "{plan:?}");
    assert_eq!(
        plan.selected_tests[0].test_file,
        "ios/Tests/AcmeAppTests/RouterTests.swift"
    );
    assert!(plan.selected_tests[0].targets[0].workspace);
    assert_eq!(plan.execution_targets.len(), 1, "{plan:?}");
    let exec = &plan.execution_targets[0];
    assert_eq!(exec.runner, "swift");
    assert_eq!(exec.config.as_deref(), Some("ios/Acme.xcworkspace"));
    assert_eq!(exec.project.as_deref(), Some("AcmeAppTests"));
    assert_eq!(exec.base_command, vec!["xcodebuild", "test"]);
    assert_eq!(
        exec.runner_args,
        vec![
            "-workspace",
            "ios/Acme.xcworkspace",
            "-scheme",
            "Acme",
            "-testPlan",
            "Acme",
            "-only-testing:AcmeAppTests/RouterTests",
        ]
    );

    let broken_root = fixture_root("swift-xcode-broken");
    let broken_plan = detailed_plan(&plan_args(&broken_root, "ios/SampleTests.swift"))
        .expect("generate broken xcode test plan");
    assert!(
        broken_plan
            .warnings
            .iter()
            .any(|w| w.r#type == "swift-xcode-incomplete" && w.file.contains("Broken.xcodeproj")),
        "expected swift-xcode-incomplete warning: {:?}",
        broken_plan.warnings
    );
}

#[test]
fn xcode_resource_selects_owning_test_target() {
    let root = fixture_root("swift-xcode-project");
    for changed in [
        "ios/Tests/AcmeAppTests/Assets.xcassets/demo.imageset/demo.png",
        "ios/Tests/AcmeAppTests/testcert.pem",
        "ios/Tests/AcmeAppTests/en.lproj/Localizable.strings",
    ] {
        let plan =
            detailed_plan(&plan_args(&root, changed)).expect("generate xcode resource test plan");

        assert_eq!(plan.selected_tests.len(), 1, "{changed}: {plan:?}");
        assert_eq!(
            plan.selected_tests[0].test_file,
            "ios/Tests/AcmeAppTests/RouterTests.swift"
        );
    }
}

#[test]
fn shared_swiftpm_and_xcode_file_selects_both_ownerships_in_plan() {
    let root = fixture_root("swift-xcode-shared-file");
    let shared = "Packages/CoreKit/Sources/CoreKit/Shared.swift";
    let plan = detailed_plan(&plan_args(&root, shared)).expect("generate plan for shared file");
    let selected: Vec<&str> = plan
        .selected_tests
        .iter()
        .map(|entry| entry.test_file.as_str())
        .collect();
    assert_eq!(
        selected,
        vec![
            "Packages/CoreKit/Tests/CoreKitTests/SharedTests.swift",
            "ios/Tests/AppTests.swift",
        ]
    );
}

#[test]
fn xcode_loaded_local_swiftpm_package_sets_package_path_on_execution_targets() {
    let root = fixture_root("swift-xcode-local-package");
    let plan = detailed_plan(&plan_args(
        &root,
        "Packages/CoreKit/Sources/CoreKit/Token.swift",
    ))
    .expect("generate plan for local SwiftPM package loaded via Xcode");
    let spm_target = plan
        .execution_targets
        .iter()
        .find(|target| target.project.as_deref() == Some("CoreKitTests"))
        .unwrap_or_else(|| panic!("missing CoreKitTests execution target: {plan:?}"));
    assert_eq!(spm_target.config.as_deref(), Some("Packages/CoreKit"));
    assert!(
        spm_target
            .runner_args
            .windows(2)
            .any(|pair| pair == ["--package-path", "Packages/CoreKit"]),
        "expected --package-path Packages/CoreKit: {spm_target:?}"
    );
}
