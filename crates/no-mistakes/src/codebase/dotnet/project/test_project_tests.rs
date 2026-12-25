use super::super::parse_msbuild_json;
use super::{apply_project_file, has_test_signals};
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

// Saved `dotnet msbuild -getProperty -getItem` output, one project each.
fn saved(file: &str) -> (PathBuf, String) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/dotnet-msbuild-evaluation")
        .join(file);
    let text = std::fs::read_to_string(&path).expect("saved file should be readable");
    (path, text)
}

#[test]
fn an_empty_is_test_project_is_judged_by_packages_msbuild_could_not_import() {
    for (name, expected) in [
        ("unrestored-xunit", true),
        ("unrestored-tunit", true),
        ("unrestored-mstest", true),
        ("restored-multi-framework-mstest", true),
        ("restored-multi-framework-assert-library", false),
        ("restored-multi-framework-platform", false),
        ("unrestored-inherited-runner", false),
        ("restored-multi-framework-inherited-runner", false),
        ("unrestored-inherited-runner-nunit", true),
        ("unrestored-library", false),
        ("unrestored-opted-out", false),
        ("restored-multi-framework-tunit", true),
        ("restored-assert-library", false),
    ] {
        let (path, output) = saved(&format!("{name}.json"));
        let facts = parse_msbuild_json(&path, &output).expect("saved output should parse");

        assert_eq!(facts.is_test, expected, "{name}");
    }
}

#[test]
fn a_runner_property_alone_counts_when_the_project_file_sets_it() {
    let (path, output) = saved("unrestored-runner.json");
    let mut facts = parse_msbuild_json(&path, &output).expect("saved output should parse");
    assert!(!facts.is_test);

    apply_project_file(&mut facts, &saved("unrestored-runner.csproj").1);

    assert!(facts.is_test);
}
