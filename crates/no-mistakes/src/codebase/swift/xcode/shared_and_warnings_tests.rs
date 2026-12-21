use super::super::tests::{fixture_root, plan_args};
use crate::swift_api;

#[test]
fn shared_swiftpm_and_xcode_file_preserves_both_ownerships() {
    let root = fixture_root("swift-xcode-shared-file");
    let shared = "Packages/CoreKit/Sources/CoreKit/Shared.swift";
    let report = swift_api::analyze_project(&root, None).expect("analyze shared-file fixture");
    assert!(report.warnings().is_empty(), "{:?}", report.warnings());

    let targets_report = report.test_targets_report(shared);
    assert!(targets_report.warnings.is_empty());
    let target_names: Vec<&str> = targets_report
        .test_targets
        .iter()
        .map(|row| row.target.as_str())
        .collect();
    assert!(
        target_names.contains(&"AppTests"),
        "missing Xcode target AppTests: {targets_report:?}"
    );
    assert!(
        target_names.contains(&"CoreKitTests"),
        "missing SwiftPM target CoreKitTests: {targets_report:?}"
    );

    let plan = crate::tests::plan::generate_plan(&plan_args(&root, shared))
        .expect("generate plan for shared file");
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
fn swift_report_surfaces_xcode_warnings_for_broken_fixture() {
    let root = fixture_root("swift-xcode-broken");
    let report = swift_api::analyze_project(&root, None).expect("analyze broken fixture");
    assert!(
        report
            .warnings()
            .iter()
            .any(|w| w.r#type == "swift-xcode-incomplete"
                && w.file.contains("Broken.xcodeproj/project.pbxproj")),
        "expected pbxproj warning: {:?}",
        report.warnings()
    );
    let importers = report.importers_report("ios/SampleTests.swift");
    let targets = report.test_targets_report("ios/SampleTests.swift");
    assert_eq!(importers.warnings, report.warnings());
    assert_eq!(targets.warnings, report.warnings());
}
