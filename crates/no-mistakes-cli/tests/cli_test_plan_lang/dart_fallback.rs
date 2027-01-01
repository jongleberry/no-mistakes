use crate::common::{fixture, run, stdout};

fn plan(root: &str, changed: &str) -> serde_json::Value {
    let output = run(&[
        "tests",
        "plan",
        "dart",
        "--root",
        root,
        "--changed-file",
        changed,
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
    serde_json::from_str(&stdout(&output)).unwrap()
}

#[test]
fn dart_test_yaml_change_falls_back_to_package_tests() {
    let root = fixture("dart-runner-config-fallback");
    let root = root.to_str().unwrap();
    let plan = plan(root, "dart_test.yaml");
    assert_eq!(plan["fallback_triggered"], true, "{plan}");
    let selected: Vec<_> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(selected, ["test/value_test.dart"], "{plan}");
}

#[test]
fn build_yaml_change_falls_back_to_package_tests() {
    let root = fixture("dart-runner-config-fallback");
    let root = root.to_str().unwrap();
    let plan = plan(root, "build.yaml");
    assert_eq!(plan["fallback_triggered"], true, "{plan}");
    let selected: Vec<_> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(selected, ["test/value_test.dart"], "{plan}");
}

#[test]
fn dart_library_change_falls_back_for_nested_and_dotted_roots() {
    let root = fixture("dart-nested-ownership");
    for package in ["packages/child", "app"] {
        let report = plan(
            root.to_str().unwrap(),
            &format!("{package}/lib/sample_test.dart"),
        );
        assert_eq!(report["fallback_triggered"], true, "{report}");
        let tests = report["selected_tests"].as_array().unwrap();
        assert_eq!(tests.len(), 1, "{report}");
        assert_eq!(
            tests[0]["test_file"],
            format!("{package}/test/example_test.dart"),
            "{report}"
        );
    }
}

#[test]
fn unrelated_build_files_do_not_trigger_dart_package_fallback() {
    let root = fixture("dart-runner-config-fallback");
    for changed in ["cloudbuild.yaml", ".github/workflows/build.yaml"] {
        let plan = plan(root.to_str().unwrap(), changed);
        assert_eq!(
            plan["selected_tests"],
            serde_json::json!([]),
            "{changed}: {plan}"
        );
    }
}
