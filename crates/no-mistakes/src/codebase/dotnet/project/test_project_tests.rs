use super::super::parse_msbuild_json;
use super::has_test_signals;
use std::collections::BTreeSet;
use std::path::PathBuf;

#[test]
fn meta_packages_are_test_packages_by_their_exact_name() {
    for (package, expected) in [
        ("TUnit", true),
        ("TUnit.Assertions", false),
        ("MSTest", true),
        ("MSTest.TestFramework", false),
    ] {
        let packages = BTreeSet::from([package.to_owned()]);

        assert_eq!(
            has_test_signals(|_| false, &packages),
            expected,
            "{package}"
        );
    }
}

#[test]
fn an_empty_is_test_project_is_judged_by_packages_msbuild_could_not_import() {
    // Saved `dotnet msbuild -getProperty -getItem` output, one project each.
    let saved = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/dotnet-msbuild-evaluation");
    for (name, expected) in [
        ("unrestored-xunit", true),
        ("unrestored-tunit", true),
        ("unrestored-mstest", true),
        ("restored-multi-framework-mstest", true),
        ("restored-multi-framework-assert-library", false),
        ("restored-multi-framework-platform", false),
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
