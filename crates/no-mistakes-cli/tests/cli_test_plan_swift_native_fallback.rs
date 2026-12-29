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
    let root = fixture("swift-test-plan");
    let diff_path = root.join("delete-core-package.diff");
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
    let selected: Vec<&str> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(
        selected,
        vec!["swift-clients/core/Tests/ExampleCoreTests/APIClientTests.swift"]
    );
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
