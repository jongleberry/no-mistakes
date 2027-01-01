// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{run, stdout};
use std::path::PathBuf;

fn fixture_root() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/swift-cross-package-target-visibility"),
    )
}

fn plan_swift(root: &std::path::Path, changed_file: &str) -> serde_json::Value {
    let output = run(&[
        "tests",
        "plan",
        "swift",
        "--full-suite-threshold",
        "off",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        changed_file,
        "--format",
        "json",
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn selected_files(plan: &serde_json::Value) -> Vec<&str> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["test_file"].as_str().unwrap())
        .collect()
}

#[test]
fn swift_cross_package_unrelated_target_does_not_select_consumer_tests() {
    let root = fixture_root();
    let plan = plan_swift(&root, "packages/ui/Sources/Screens/ScreenModel.swift");
    assert_eq!(plan["fallback_triggered"], false);
    assert_eq!(
        selected_files(&plan),
        vec!["packages/ui/Tests/UITests/ScreenModelTests.swift"]
    );

    let impacted = run(&[
        "impacted-checks",
        "--root",
        root.to_str().unwrap(),
        "packages/ui/Sources/Screens/ScreenModel.swift",
        "--format",
        "json",
    ]);
    assert!(
        impacted.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&impacted.stderr)
    );
    let report: serde_json::Value = serde_json::from_str(&stdout(&impacted)).unwrap();
    let checks = report["checks"].as_array().unwrap();
    assert_eq!(checks.len(), 1);
    assert_eq!(
        checks[0]["files"],
        serde_json::json!(["packages/ui/Tests/UITests/ScreenModelTests.swift"])
    );
}

#[test]
fn swift_cross_package_direct_and_transitive_targets_select_consumer_tests() {
    let root = fixture_root();
    let direct = plan_swift(&root, "packages/ui/Sources/Strings/Catalog.swift");
    assert_eq!(direct["fallback_triggered"], false);
    assert_eq!(
        selected_files(&direct),
        vec![
            "packages/mobile/Tests/MobileTests/HomeTests.swift",
            "packages/ui/Tests/UITests/ScreenModelTests.swift",
        ]
    );

    let transitive = plan_swift(&root, "packages/ui/Sources/CoreTypes/SharedId.swift");
    assert_eq!(transitive["fallback_triggered"], false);
    assert_eq!(
        selected_files(&transitive),
        vec![
            "packages/mobile/Tests/MobileTests/HomeTests.swift",
            "packages/ui/Tests/UITests/ScreenModelTests.swift",
        ]
    );
}

#[test]
fn native_linked_input_swift_testable_and_public_controls() {
    let root = fixture_root();
    let local = plan_swift(&root, "packages/ui/Sources/Screens/Caption.swift");
    assert_eq!(
        selected_files(&local),
        ["packages/ui/Tests/UITests/ScreenModelTests.swift"]
    );
    let shared = plan_swift(&root, "packages/ui/Sources/Strings/Catalog.swift");
    assert_eq!(
        selected_files(&shared),
        [
            "packages/mobile/Tests/MobileTests/HomeTests.swift",
            "packages/ui/Tests/UITests/ScreenModelTests.swift",
        ]
    );
}
