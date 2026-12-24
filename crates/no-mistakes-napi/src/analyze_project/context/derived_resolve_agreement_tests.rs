use super::*;
use crate::analyze_project::analyze_project_json_impl;
use serde_json::json;

#[test]
fn dependencies_keep_covering_provenance_while_the_derived_check_matches_standalone() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/nested-discovery/covering-beats-nearest-uncovered"),
    );
    let output = analyze_project_json_impl(crate::options::test_json_arg(
        json!({"root": root, "reports": [
            {"type":"dependencies","id":"closure","files":["feature/importer.ts"],"relationships":["import-static"]},
            {"type":"resolveCheckDependencies","dependencyReportIds":["closure"]}
        ]}).to_string(),
    ))
    .unwrap();
    let value: Value = serde_json::from_str(&output).unwrap();
    assert_eq!(
        value["reports"][0]["result"]["tsconfig_provenance"][0]["config"], "tsconfig.json",
        "{value}"
    );
    let standalone: Value = serde_json::from_str(
        &crate::queries::resolve_check_json_impl(crate::options::test_json_arg(
            json!({ "root": root, "files": ["feature/importer.ts"] }).to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    let result = value["reports"][1]["result"]["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|result| result["file"] == "feature/importer.ts")
        .unwrap();
    assert_eq!(result, &standalone["results"][0]);
}

#[test]
fn derived_resolve_check_matches_standalone_when_the_nearest_config_excludes_the_file() {
    // The nested config excludes the test file while the root config covers
    // it. Standalone resolve checks use the nearest config either way, so the
    // derived check must agree instead of switching to the covering ancestor.
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/codebase/dependencies/tsconfig-nearest-agreement"),
    )
    .display()
    .to_string();
    let standalone: Value = serde_json::from_str(
        &crate::queries::resolve_check_json_impl(crate::options::test_json_arg(
            json!({ "root": root, "files": ["nested/src/value.test.ts"] }).to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        standalone["results"][0]["imports"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["specifier"] == "@/value")
            .unwrap()["status"],
        "resolved",
        "the nearest config declares the alias even though it excludes the file: {standalone}"
    );
    let derived: Value = serde_json::from_str(
        &analyze_project_json_impl(crate::options::test_json_arg(
            json!({"root": root, "reports": [
                {"type":"dependencies","id":"closure","files":["nested/src/value.test.ts"],"relationships":["import-static"]},
                {"type":"resolveCheckDependencies","dependencyReportIds":["closure"]}
            ]}).to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    let result = derived["reports"][1]["result"]["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|result| result["file"] == "nested/src/value.test.ts")
        .unwrap();
    assert_eq!(result, &standalone["results"][0], "{derived}");
}
