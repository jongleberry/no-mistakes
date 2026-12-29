// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
//! A cross-namespace import already selects one test and prevents a fallback.
//! A second test in the declaration's own namespace needs no import.
use crate::common::{fixture, run, stdout};
use serde_json::Value;

fn assert_peers<const N: usize>(case: &str, framework: &str, source: &str, expected: [&str; N]) {
    let root = fixture(case);
    let output = run(&[
        "tests",
        "plan",
        framework,
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        source,
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    let selected: Vec<_> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(selected, expected);
}

#[test]
fn java_package_peer_needs_no_import() {
    assert_peers(
        "jvm-package-peers",
        "java",
        "src/main/java/orchard/Pear.java",
        [
            "src/test/java/market/ImportedTest.java",
            "src/test/java/market/NestedStaticTest.java",
            "src/test/java/market/NestedWildcardTest.java",
            "src/test/java/market/QualifiedTest.java",
            "src/test/java/market/StaticTest.java",
            "src/test/java/market/WildcardTest.java",
            "src/test/java/orchard/LocalTest.java",
            "src/test/java/orchard/NestedTest.java",
        ],
    );
}

#[test]
fn kotlin_package_peer_needs_no_import() {
    assert_peers(
        "jvm-package-peers",
        "kotlin",
        "src/main/kotlin/orchard/Plum.kt",
        [
            "src/test/kotlin/market/ImportedTest.kt",
            "src/test/kotlin/orchard/LocalTest.kt",
        ],
    );
}

#[test]
fn php_alias_references_select_only_consumers() {
    assert_peers(
        "php-alias",
        "php",
        "src/Pear.php",
        ["tests/HiddenTest.php", "tests/KnownTest.php"],
    );
}

#[test]
fn php_namespace_peer_needs_no_import() {
    assert_peers(
        "php-namespace-peers",
        "php",
        "src/Apple.php",
        ["tests/ImportedTest.php", "tests/LocalTest.php"],
    );
}

#[test]
fn java_annotation_users_are_kept_alongside_class_literals() {
    assert_peers(
        "jvm-package-peers",
        "java",
        "src/main/java/orchard/Ripe.java",
        [
            "src/test/java/market/RipeImportTest.java",
            "src/test/java/orchard/LiteralTest.java",
            "src/test/java/orchard/MarkedTest.java",
            "src/test/java/orchard/RatedTest.java",
        ],
    );
}

#[test]
fn php_mock_references_select_only_consumers() {
    assert_peers(
        "php-mock",
        "php",
        "src/Pear.php",
        [
            "tests/CustomTest.php",
            "tests/DoubleQuotedNamedTest.php",
            "tests/DoubleQuotedTest.php",
            "tests/HiddenTest.php",
            "tests/KnownTest.php",
            "tests/NamedBuilderTest.php",
            "tests/NamedMockTest.php",
            "tests/NamedMockTypeTest.php",
            "tests/NamedPartialMockTest.php",
            "tests/NamedPartialMockTypeTest.php",
            "tests/NamedStubTest.php",
            "tests/NamedStubTypeTest.php",
        ],
    );
}

#[test]
fn parsed_reference_alone_keeps_fallback_for_dynamic_users() {
    let root = fixture("php-namespace-peers");
    let output = run(&[
        "tests",
        "plan", "php",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "src/Seed.php",
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(plan["fallback_triggered"], true, "{plan}");
    assert!(plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .any(|test| test["test_file"] == "tests/MockTest.php"));
}
