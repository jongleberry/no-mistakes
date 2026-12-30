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
