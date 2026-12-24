use super::super::parse_msbuild_json;
use super::has_test_signals;
use std::collections::BTreeSet;
use std::path::PathBuf;

#[test]
fn tunit_is_a_test_package_but_its_assertion_library_is_not() {
    for (package, expected) in [("TUnit", true), ("TUnit.Assertions", false)] {
        let packages = BTreeSet::from([package.to_owned()]);

        assert_eq!(
            has_test_signals(|_| false, &packages),
            expected,
            "{package}"
        );
    }
}

#[test]
fn an_empty_is_test_project_is_judged_by_packages_only_without_package_files() {
    // Saved `dotnet msbuild -getProperty -getItem` output, one project each.
    let saved = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/dotnet-msbuild-evaluation");
    for (name, expected) in [
        ("unrestored-xunit", true),
        ("unrestored-tunit", true),
        ("unrestored-runner", true),
        ("unrestored-library", false),
        ("unrestored-opted-out", false),
        ("restored-multi-framework-tunit", true),
        ("restored-assert-library", false),
    ] {
        let path = saved.join(format!("{name}.json"));
        let output = std::fs::read_to_string(&path).expect("saved output should be readable");
        let facts = parse_msbuild_json(&path, &output).expect("saved output should parse");

        assert_eq!(facts.is_test, expected, "{name}");
    }
}
