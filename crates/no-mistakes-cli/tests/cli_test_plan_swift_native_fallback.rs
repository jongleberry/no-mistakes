use std::path::Path;

use crate::common;

use common::{fixture, run, stdout};

#[test]
fn test_plan_swift_falls_back_when_source_graph_is_unconfigured() {
    let root = fixture("swift-test-plan").join("swift-clients");
    // A source file without a configured graph can only fall back to the full
    // suite when the caller explicitly opts in to global fallback behavior.
    let output = run(&[
        "test",
        "plan", "swift",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "core/Sources/ExampleAPI/Endpoint.swift",
        "--global-config-fallback",
        "true",
        "--json",
    ]);

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(plan["fallback_triggered"], true);
    assert!(plan["fallback_reason"]
        .as_str()
        .unwrap()
        .contains("swift source impact"));

    let selected: Vec<&str> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(
        selected,
        vec![
            "apps/android/Tests/ExampleAndroidTests/DeviceTests.swift",
            "core/Tests/ExampleCoreTests/APIClientTests.swift",
            "ui/Tests/ExampleUITests/RSSFeedListViewModelTests.swift",
        ]
    );
    let core = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .find(|test| test["test_file"] == "core/Tests/ExampleCoreTests/APIClientTests.swift")
        .unwrap();
    assert_eq!(
        core["targets"][0]["base_command"],
        serde_json::json!(["swift", "test"])
    );
    assert_eq!(
        core["targets"][0]["runner_args"],
        serde_json::json!(["--filter", "ExampleCoreTests"])
    );
}

#[test]
fn test_plan_swift_manifest_without_global_opt_in_does_not_expand_to_package_tests() {
    let root = fixture("swift-test-plan");
    let config = root.join("no-trigger.no-mistakes.yml");
    let output = run(&[
        "test",
        "plan",
        "swift",
        "--root",
        root.to_str().unwrap(),
        "--config",
        config.to_str().unwrap(),
        "--changed-file",
        "swift-clients/core/Package.swift",
        "--json",
    ]);

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(plan["fallback_triggered"], false);
    assert!(plan["selected_tests"].as_array().unwrap().is_empty());
}

#[test]
fn test_plan_swift_deleted_package_manifest_scopes_native_fallback_to_package_tests() {
    let selected = deleted_package_tests(&fixture("swift-test-plan"), "delete-core-package.diff");
    assert_eq!(
        selected,
        vec!["swift-clients/core/Tests/ExampleCoreTests/APIClientTests.swift"]
    );
}

#[test]
fn test_plan_swift_deleted_package_manifest_with_two_packages() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-manifest-trigger");
    let selected = deleted_package_tests(&root, "delete.diff");
    assert_eq!(selected, vec!["ink/Tests/InkTests/InkTests.swift"]);
}

fn deleted_package_tests(root: &Path, diff: &str) -> Vec<String> {
    let diff_path = root.join(diff);
    let output = run(&[
        "test",
        "plan",
        "swift",
        "--root",
        root.to_str().unwrap(),
        "--diff",
        diff_path.to_str().unwrap(),
        "--json",
    ]);

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(plan["fallback_triggered"], true);
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn swift_inherited_alias_preserves_xctest_class_candidates() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-inherited-alias");
    let local = "App/Tests/AppTests/Local.swift";
    let inherited = "App/Tests/AppTests/Inherited.swift";
    let qualified = "App/Tests/AppTests/Qualified.swift";
    let ordinary = "Plain/Tests/PlainTests/Ordinary.swift";
    let output = run(&[
        "tests",
        "plan", "swift",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        inherited,
        "--changed-file",
        local,
        "--changed-file",
        qualified,
        "--changed-file",
        ordinary,
        "--format",
        "json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let selected = report["selected_tests"].as_array().unwrap();
    for (path, project, support) in [
        (local, "AppTests", false),
        (inherited, "AppTests", false),
        (qualified, "AppTests", true),
        (ordinary, "PlainTests", true),
    ] {
        let entry = selected
            .iter()
            .find(|file| file["test_file"] == path)
            .unwrap();
        assert_eq!(entry["kind"] == "support", support, "{entry}");
        assert_eq!(entry["targets"][0]["project"], project);
        assert!(entry["reasons"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["path"] == serde_json::json!([path])));
    }
}

#[test]
fn secondary_swift_owner_reaches_the_whole_consumer_target() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-secondary-owner");
    let output = run(&[
        "tests",
        "plan", "swift",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "Checks/Second.swift",
        "--global-config-fallback",
        "false",
        "--format",
        "json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(report["fallback_triggered"], false);
    let selected = report["selected_tests"].as_array().unwrap();
    for path in [
        "Tests/Consumer/Independent.swift",
        "Tests/Consumer/Use.swift",
    ] {
        assert_eq!(
            selected
                .iter()
                .filter(|file| file["test_file"] == path)
                .count(),
            1,
            "{report}"
        );
    }
}

/// Whether the plan runs the whole suite, and its filter.
fn unit_value_plan(case: &str) -> (bool, String) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/swift-unit-value")
        .join(case);
    let output = run(&[
        "tests",
        "plan", "swift",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "Tests/DemoTests/SaverTests.swift",
        "--json",
    ]);
    assert!(output.status.success(), "{case}: {output:?}");
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let filter = &plan["execution_targets"][0]["runner_args"][3];
    (
        plan["selected_tests"][0]["full_suite"].as_bool().unwrap(),
        filter.as_str().unwrap().to_string(),
    )
}

#[test]
fn test_plan_swift_narrows_a_file_with_a_unit_value_but_not_a_broken_one() {
    let narrow = (false, r"^DemoTests\.(SaverTests)/".to_string());
    assert_eq!(unit_value_plan("void"), narrow);
    assert_eq!(unit_value_plan("unit"), narrow);
    // It has a valid `()` and `let = 3`, so its test classes are not certain.
    let whole = (true, "DemoTests".to_string());
    assert_eq!(unit_value_plan("missing-name"), whole);
}

fn configured_fallback_plan(extra_args: &[&str]) -> serde_json::Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-configured-fallback");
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

fn assert_unconfigured_warning(plan: &serde_json::Value, file: &str) {
    let warning = plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["type"] == "unconfigured-swift-test" && w["file"] == file)
        .unwrap_or_else(|| panic!("missing unconfigured-swift-test warning for {file}: {plan}"));
    let message = warning["message"].as_str().unwrap();
    for key in ["tests.swift.packages", "tests.swift.xcode", "tests.swift.projects"] {
        assert!(message.contains(key), "missing {key} in {message}");
    }
}

fn plan_in_fixture(rel: &str, extra_args: &[&str]) -> serde_json::Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(rel);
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

#[test]
fn swift_configured_packages_skip_unconfigured_xcodegen_tests_in_fallback() {
    let plan = configured_fallback_plan(&["--changed-file", "configs/swift-global.yml"]);
    assert_eq!(plan["fallback_triggered"], true, "{plan}");
    assert_eq!(
        selected_test_files(&plan),
        vec!["packages/core/Tests/CoreTests/WidgetTests.swift"],
        "{plan}"
    );
    assert_unconfigured_warning(&plan, "apps/mobile/Tests/MobileAppTests.swift");
    let unlisted = plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| {
            w["type"] == "unconfigured-swift-test"
                && w["file"] == "packages/core/Extra/Tests/UnlistedTests/UnlistedTests.swift"
        })
        .unwrap_or_else(|| panic!("missing warning for unlisted package test: {plan}"));
    let unlisted_msg = unlisted["message"].as_str().unwrap();
    assert!(unlisted_msg.contains("Swift package `packages/core`"), "{unlisted_msg}");
    assert!(unlisted_msg.contains("belongs to no test target"), "{unlisted_msg}");
    let targets = plan["execution_targets"].as_array().unwrap();
    assert_eq!(targets.len(), 1, "{plan}");
    assert_eq!(targets[0]["config"], "packages/core");
    assert!(targets[0]["runner_args"]
        .as_array()
        .unwrap()
        .windows(2)
        .any(|pair| pair == ["--package-path", "packages/core"]));

    let direct = configured_fallback_plan(&["--changed-file", "apps/mobile/Tests/MobileAppTests.swift"]);
    assert_eq!(direct["fallback_triggered"], false, "{direct}");
    assert!(selected_test_files(&direct).is_empty(), "{direct}");
    assert_eq!(
        direct["unaccounted_changed_files"],
        serde_json::json!(["apps/mobile/Tests/MobileAppTests.swift"]),
        "{direct}"
    );
    assert_unconfigured_warning(&direct, "apps/mobile/Tests/MobileAppTests.swift");

    let targeted = configured_fallback_plan(&["--changed-file", "packages/core/Sources/Core/Widget.swift"]);
    assert_eq!(targeted["fallback_triggered"], false, "{targeted}");
    assert_eq!(
        selected_test_files(&targeted),
        vec!["packages/core/Tests/CoreTests/WidgetTests.swift"],
        "{targeted}"
    );
    assert!(
        !targeted["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["type"] == "unconfigured-swift-test"),
        "{targeted}"
    );
}

#[test]
fn swift_configured_xcode_skips_unconfigured_xcodegen_tests_in_fallback() {
    let plan = configured_fallback_plan(&[
        "--config",
        "xcode-only.no-mistakes.yml",
        "--changed-file",
        "configs/swift-global.yml",
    ]);
    assert_eq!(plan["fallback_triggered"], true, "{plan}");
    assert_eq!(
        selected_test_files(&plan),
        vec!["apps/mac/Tests/MacAppTests.swift"],
        "{plan}"
    );
    assert_unconfigured_warning(&plan, "apps/mobile/Tests/MobileAppTests.swift");
    assert_eq!(
        plan["execution_targets"][0]["base_command"],
        serde_json::json!(["xcodebuild", "test"])
    );
}

#[test]
fn swift_incomplete_package_manifest_keeps_fallback_inside_that_package_only() {
    let plan = configured_fallback_plan(&[
        "--config",
        "incomplete.no-mistakes.yml",
        "--changed-file",
        "configs/swift-global.yml",
    ]);
    assert_eq!(plan["fallback_triggered"], true, "{plan}");
    assert_eq!(
        selected_test_files(&plan),
        vec![
            "packages/core/Tests/CoreTests/WidgetTests.swift",
            "packages/dynamic/Extra/Tests/DynamicTests/DynamicTests.swift",
            "packages/dynamic/Nested/Tests/NestedTests/NestedTests.swift",
        ],
        "{plan}"
    );
    assert_unconfigured_warning(&plan, "apps/mobile/Tests/MobileAppTests.swift");
    let nested_unlisted = plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| {
            w["type"] == "unconfigured-swift-test"
                && w["file"]
                    == "packages/dynamic/Nested/Extra/Tests/NestedUnlisted/NestedUnlistedTests.swift"
        })
        .unwrap_or_else(|| panic!("missing warning for nested unlisted test: {plan}"));
    let nested_msg = nested_unlisted["message"].as_str().unwrap();
    assert!(nested_msg.contains("Swift package `packages/dynamic/Nested`"), "{nested_msg}");
    assert!(nested_msg.contains("belongs to no test target"), "{nested_msg}");
}

#[test]
fn swift_incomplete_xcode_projects_retain_folder_fallback_only() {
    for case in [
        "missing-pbxproj",
        "malformed-pbxproj",
        "unresolved-group",
        "unresolved-sync-group",
    ] {
        let rel = format!("swift-xcode-incomplete-fallback/{case}");
        let plan = plan_in_fixture(&rel, &["--changed-file", "configs/swift-global.yml"]);
        assert_eq!(plan["fallback_triggered"], true, "{case}: {plan}");
        assert_eq!(
            selected_test_files(&plan),
            vec!["apps/broken/Tests/BrokenAppTests.swift"],
            "{case}: {plan}"
        );
        assert_unconfigured_warning(&plan, "apps/mobile/Tests/MobileAppTests.swift");
    }
}

#[test]
fn swift_missing_or_malformed_package_manifests_retain_package_fallback_only() {
    for (case, expected) in [
        (
            "missing-manifest",
            vec![
                "packages/missing/Sub/Tests/SubTests.swift",
                "packages/missing/Tests/MissingTests/MissingTests.swift",
            ],
        ),
        (
            "malformed-manifest",
            vec!["packages/broken/Sub/Tests/BrokenTests.swift"],
        ),
    ] {
        let rel = format!("swift-package-incomplete-fallback/{case}");
        let plan = plan_in_fixture(&rel, &["--changed-file", "configs/swift-global.yml"]);
        assert_eq!(plan["fallback_triggered"], true, "{case}: {plan}");
        assert_eq!(selected_test_files(&plan), expected, "{case}: {plan}");
        assert_unconfigured_warning(&plan, "apps/mobile/Tests/MobileAppTests.swift");
    }
}
