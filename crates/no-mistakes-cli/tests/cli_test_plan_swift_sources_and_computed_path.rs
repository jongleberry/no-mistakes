// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use std::path::Path;

use crate::common::{run, stdout};

fn fixture_plan(name: &str, extra_args: &[&str]) -> serde_json::Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(name);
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

fn selected_files(plan: &serde_json::Value) -> Vec<&str> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["test_file"].as_str().unwrap())
        .collect()
}

fn unconfigured_files(plan: &serde_json::Value) -> Vec<&str> {
    plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|w| w["type"] == "unconfigured-swift-test")
        .map(|w| w["file"].as_str().unwrap())
        .collect()
}

fn assert_warning_mentions_package(plan: &serde_json::Value, file: &str, package: &str) {
    let warning = plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["type"] == "unconfigured-swift-test" && w["file"] == file)
        .unwrap_or_else(|| panic!("missing unconfigured-swift-test warning for {file}: {plan}"));
    let msg = warning["message"].as_str().unwrap();
    assert!(
        msg.contains(&format!("Swift package `{package}`"))
            && msg.contains("belongs to no test target"),
        "unexpected warning message: {msg}"
    );
}

#[test]
fn swift_explicit_sources_warns_for_unlisted_files_and_keeps_exclusions_quiet() {
    let fx = "swift-explicit-sources-warning";
    let orphan = fixture_plan(fx, &["--changed-file", "Tests/CoreTests/Orphan.swift"]);
    assert!(selected_files(&orphan).is_empty(), "{orphan}");
    assert_eq!(
        orphan["unaccounted_changed_files"],
        serde_json::json!(["Tests/CoreTests/Orphan.swift"]),
        "{orphan}"
    );
    assert_eq!(
        unconfigured_files(&orphan),
        vec!["Tests/CoreTests/Orphan.swift"]
    );
    assert_warning_mentions_package(&orphan, "Tests/CoreTests/Orphan.swift", ".");

    let custom = fixture_plan(fx, &["--changed-file", "Checks/OrphanCheck.swift"]);
    assert!(selected_files(&custom).is_empty(), "{custom}");
    assert_eq!(
        unconfigured_files(&custom),
        vec!["Checks/OrphanCheck.swift"]
    );
    assert_warning_mentions_package(&custom, "Checks/OrphanCheck.swift", ".");

    for excluded in [
        "Tests/CoreTests/ManifestExcluded.swift",
        "Tests/CoreTests/PolicyExcluded.swift",
        "Tests/CoreTests/PolicyExcludedUnlisted.swift",
    ] {
        let plan = fixture_plan(fx, &["--changed-file", excluded]);
        assert!(selected_files(&plan).is_empty(), "{excluded}: {plan}");
        assert!(
            unconfigured_files(&plan).is_empty(),
            "{excluded} should stay quiet: {plan}"
        );
    }

    for included in [
        "Tests/CoreTests/Included.swift",
        "Checks/SelectedCheck.swift",
    ] {
        let plan = fixture_plan(fx, &["--changed-file", included]);
        assert_eq!(selected_files(&plan), vec![included], "{plan}");
        assert!(unconfigured_files(&plan).is_empty(), "{included}: {plan}");
    }

    let fallback = fixture_plan(fx, &["--changed-file", "configs/swift-global.yml"]);
    assert_eq!(
        selected_files(&fallback),
        vec![
            "Checks/SelectedCheck.swift",
            "Tests/CoreTests/Included.swift"
        ],
        "{fallback}"
    );
    assert_eq!(
        unconfigured_files(&fallback),
        vec!["Checks/OrphanCheck.swift", "Tests/CoreTests/Orphan.swift"],
        "{fallback}"
    );
}

#[test]
fn swift_computed_non_test_target_path_suppresses_warning_without_widening_selection() {
    let fx = "swift-computed-target-path-quiet";
    let helper = fixture_plan(
        fx,
        &[
            "--changed-file",
            "packages/computed-lib/CustomLib/Core/Tests/CoreTestHelper.swift",
        ],
    );
    assert!(selected_files(&helper).is_empty(), "{helper}");
    assert!(unconfigured_files(&helper).is_empty(), "{helper}");

    let mobile = fixture_plan(
        fx,
        &["--changed-file", "apps/mobile/Tests/MobileAppTests.swift"],
    );
    assert!(selected_files(&mobile).is_empty(), "{mobile}");
    assert_eq!(
        unconfigured_files(&mobile),
        vec!["apps/mobile/Tests/MobileAppTests.swift"]
    );

    let nested = fixture_plan(
        fx,
        &[
            "--changed-file",
            "packages/computed-lib/Nested/Extra/Tests/NestedOrphanTests.swift",
        ],
    );
    assert!(selected_files(&nested).is_empty(), "{nested}");
    assert_warning_mentions_package(
        &nested,
        "packages/computed-lib/Nested/Extra/Tests/NestedOrphanTests.swift",
        "packages/computed-lib/Nested",
    );

    let fallback = fixture_plan(fx, &["--changed-file", "configs/swift-global.yml"]);
    assert_eq!(
        selected_files(&fallback),
        vec![
            "packages/computed-lib/Nested/Tests/NestedTests/NestedTests.swift",
            "packages/computed-lib/Tests/CoreTests/WidgetTests.swift",
        ],
        "{fallback}"
    );
    assert_eq!(
        unconfigured_files(&fallback),
        vec![
            "apps/mobile/Tests/MobileAppTests.swift",
            "packages/computed-lib/Nested/Extra/Tests/NestedOrphanTests.swift",
        ],
        "{fallback}"
    );
}
