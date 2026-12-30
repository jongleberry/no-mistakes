use crate::common::{fixture, run, stdout};

#[test]
fn dart_library_named_like_a_test_is_not_a_test() {
    let root = fixture("dart-lib-test-name");
    let output = run(&[
        "tests",
        "plan",
        "dart",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "lib/value.dart",
        "--full-suite-threshold",
        "off",
        "--format",
        "json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    let selected: Vec<_> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(selected, ["test/value_test.dart"], "{plan}");
}

#[test]
fn dart_integration_test_plan_selects_tests_outside_test_dir() {
    let root = fixture("dart-integration-test-plan");
    let root = root.to_str().unwrap();
    let output = run(&[
        "tests",
        "plan",
        "dart",
        "--root",
        root,
        "--changed-file",
        "lib/value.dart",
        "--full-suite-threshold",
        "off",
        "--format",
        "json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report = serde_json::from_str::<serde_json::Value>(&stdout(&output)).unwrap();
    let selected: Vec<_> = report["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(
        selected,
        [
            "integration_test/value_test.dart",
            "lib/test/inside_test.dart",
            "test/value_test.dart"
        ],
        "{report}"
    );
}
