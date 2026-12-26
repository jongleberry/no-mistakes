//! A cross-package import already selects one test and prevents a fallback.
//! A second test in the declaration's own package needs no import.
use crate::common::{fixture, run, stdout};
use serde_json::Value;

fn assert_package_peers(framework: &str, source: &str, extension: &str) {
    let root = fixture("jvm-package-peers");
    let output = run(&[
        "tests",
        "plan",
        framework,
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
    assert_eq!(
        selected,
        [
            format!("src/test/{framework}/market/ImportedTest.{extension}"),
            format!("src/test/{framework}/orchard/LocalTest.{extension}"),
        ]
    );
}

#[test]
fn java_package_peer_needs_no_import() {
    assert_package_peers("java", "src/main/java/orchard/Pear.java", "java");
}

#[test]
fn kotlin_package_peer_needs_no_import() {
    assert_package_peers("kotlin", "src/main/kotlin/orchard/Plum.kt", "kt");
}
