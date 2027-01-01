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
            "lib/value_test.dart",
            "test/value_test.dart"
        ],
        "{report}"
    );
}

#[test]
fn dart_package_rooted_under_lib_keeps_its_tests() {
    let root = fixture("dart-package-root-segments");
    let root = root.to_str().unwrap();
    let output = run(&[
        "tests",
        "plan",
        "dart",
        "--root",
        root,
        "--changed-file",
        "lib/my_app/lib/value.dart",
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
    assert_eq!(selected, ["lib/my_app/test/value_test.dart"], "{report}");
}

#[test]
fn dart_package_rooted_under_test_excludes_its_main_less_library() {
    let root = fixture("dart-package-root-segments");
    let root = root.to_str().unwrap();
    let output = run(&[
        "tests",
        "plan",
        "dart",
        "--root",
        root,
        "--changed-file",
        "test/sample_test/lib/value.dart",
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
        ["test/sample_test/test/value_test.dart"],
        "{report}"
    );
}

#[test]
fn dart_targets_keep_possible_entry_points() {
    let root = fixture("dart-entry-points");
    let output = run(&[
        "tests",
        "targets",
        "dart",
        "--root",
        root.to_str().unwrap(),
        "lib/sample_test.dart",
        "lib/raw_test.dart",
        "lib/symbol_test.dart",
        "lib/export_test.dart",
        "lib/part_test.dart",
        "lib/broken_test.dart",
        "--json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let files: Vec<_> = report["tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["testFile"].as_str().unwrap())
        .collect();
    assert_eq!(
        files,
        [
            "lib/broken_test.dart",
            "lib/export_test.dart",
            "lib/part_test.dart",
            "lib/raw_test.dart",
            "lib/symbol_test.dart"
        ],
        "{report}"
    );
    assert_eq!(report["warnings"][0]["file"], "lib/sample_test.dart");
}

#[test]
fn dart_filter_excludes_libraries_even_without_any_suites() {
    for (name, expected) in [
        ("dart-library-only", vec![]),
        ("dart-lib-test-name", vec!["test/value_test.dart"]),
    ] {
        let root = fixture(name);
        let output = run(&[
            "dependents",
            "lib/value.dart",
            "--root",
            root.to_str().unwrap(),
            "--test",
            "dart",
            "--format",
            "json",
        ]);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        let paths: Vec<_> = report["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|file| file["path"].as_str().unwrap())
            .collect();
        assert_eq!(paths, expected, "{report}");
    }
}
