// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use std::path::Path;

use crate::common::{run, stdout};

fn root_package_plan(extra_args: &[&str]) -> serde_json::Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-root-package-unconfigured-app");
    let mut args = vec![
        "tests",
        "plan",
        "swift",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ];
    args.extend_from_slice(extra_args);
    let output = run(&args);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn selected_test_files(plan: &serde_json::Value) -> Vec<&str> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["test_file"].as_str().unwrap())
        .collect()
}

fn unconfigured_warnings(plan: &serde_json::Value) -> Vec<&serde_json::Value> {
    plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|w| w["type"] == "unconfigured-swift-test")
        .collect()
}

fn assert_package_warning(warning: &serde_json::Value, prefix: &str, file: &str, package: &str) {
    assert_eq!(warning["file"], file, "{warning}");
    let message = warning["message"].as_str().unwrap();
    assert!(
        message.starts_with(prefix),
        "expected prefix {prefix:?} in {message}"
    );
    assert!(
        message.contains(&format!("Swift package `{package}`")),
        "missing package `{package}` in {message}"
    );
    assert!(
        message.contains("belongs to no test target"),
        "missing no-target wording in {message}"
    );
    for key in [
        "tests.swift.packages",
        "tests.swift.xcode",
        "tests.swift.projects",
    ] {
        assert!(message.contains(key), "missing {key} in {message}");
    }
}

#[test]
fn swift_root_package_fallback_warns_only_for_unowned_tests() {
    let plan = root_package_plan(&["--changed-file", "configs/swift-global.yml"]);
    assert_eq!(plan["fallback_triggered"], true, "{plan}");
    assert_eq!(
        selected_test_files(&plan),
        vec![
            "Tests/CoreTests/WidgetTests.swift",
            "packages/nested/Tests/NestedTests/NestedTests.swift",
        ],
        "{plan}"
    );
    let warnings = unconfigured_warnings(&plan);
    assert_eq!(warnings.len(), 2, "{plan}");
    assert_package_warning(
        warnings[0],
        "Fallback skipped",
        "apps/mobile/Tests/MobileAppTests.swift",
        ".",
    );
    assert_package_warning(
        warnings[1],
        "Fallback skipped",
        "packages/nested/Extra/Tests/NestedOrphanTests.swift",
        "packages/nested",
    );
}

#[test]
fn swift_root_package_direct_edit_of_unconfigured_app_test_warns() {
    let plan = root_package_plan(&["--changed-file", "apps/mobile/Tests/MobileAppTests.swift"]);
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    assert!(selected_test_files(&plan).is_empty(), "{plan}");
    assert_eq!(
        plan["unaccounted_changed_files"],
        serde_json::json!(["apps/mobile/Tests/MobileAppTests.swift"]),
        "{plan}"
    );
    let warnings = unconfigured_warnings(&plan);
    assert_eq!(warnings.len(), 1, "{plan}");
    assert_package_warning(
        warnings[0],
        "Skipped",
        "apps/mobile/Tests/MobileAppTests.swift",
        ".",
    );
}

#[test]
fn swift_root_package_direct_edits_to_owned_excluded_and_non_test_files_do_not_warn() {
    let owned = root_package_plan(&["--changed-file", "Tests/CoreTests/WidgetTests.swift"]);
    assert_eq!(
        selected_test_files(&owned),
        vec!["Tests/CoreTests/WidgetTests.swift"],
        "{owned}"
    );
    assert!(unconfigured_warnings(&owned).is_empty(), "{owned}");

    for file in [
        "Tests/CoreTests/Excluded/Tests/ExcludedTests.swift",
        "Sources/Core/Fixtures/Tests/FixtureTests.swift",
        "Sources/Core/Tests/CoreTestSupport.swift",
        "apps/mobile/Sources/MobileApp.swift",
    ] {
        let plan = root_package_plan(&["--changed-file", file]);
        assert!(
            unconfigured_warnings(&plan).is_empty(),
            "unexpected warning for {file}: {plan}"
        );
    }
}
