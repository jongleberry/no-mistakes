use super::super::parse_msbuild_json;
use std::path::PathBuf;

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
