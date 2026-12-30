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
    let alias = standalone["results"][0]["imports"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["specifier"] == "@/value")
        .unwrap();
    assert_eq!(
        alias["status"], "resolved",
        "the nearest config declares the alias even though it excludes the file: {standalone}"
    );
    assert_eq!(alias["compilerTarget"], "nested/src/value.ts");
    assert_eq!(alias["runtimeTarget"], "nested/src/value.ts");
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

#[test]
fn derived_resolve_check_matches_standalone_where_an_alias_has_no_file() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/resolve-check-alias-fallthrough/fixture"),
    );
    let files = [
        "emit/automatic/pragma.tsx",
        "emit/classic.tsx",
        "emit/decorated.ts",
        "emit/namespaced.ts",
        "emit/native/conditional.ts",
        "emit/native/neutral.ts",
        "emit/native/paired.ts",
        "emit/native/view.tsx",
        "emit/preserve/nullable.ts",
        "emit/preserve/view.tsx",
        "emit/rest.ts",
        "src/ambient.d.ts",
        "emit/automatic/comment.tsx",
        "emit/ordinary.ts",
        "emit/native/mixed.ts",
        "emit/native/separate.ts",
        "emit/native/different.ts",
        "emit/native/nullable.ts",
        "emit/array.ts",
        "emit/automatic/view.tsx",
        "src/correct.ts",
        "src/missing.ts",
        "src/nested.ts",
        "src/shape-types.ts",
        "src/shape-values.ts",
        "src/unjudged.ts",
        "strict/kept.ts",
        "strict/typed.ts",
        "strict/erase/erased.ts",
    ];
    let standalone: Value = serde_json::from_str(
        &crate::queries::resolve_check_json_impl(crate::options::test_json_arg(
            json!({ "root": root, "files": files }).to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    let output = analyze_project_json_impl(crate::options::test_json_arg(
        json!({"root": root, "reports": [
            {"type":"dependencies","id":"closure","files":files,"relationships":["import-static"]},
            {"type":"resolveCheckDependencies","dependencyReportIds":["closure"]}
        ]})
        .to_string(),
    ))
    .unwrap();
    let value: Value = serde_json::from_str(&output).unwrap();
    let derived = &value["reports"][1]["result"];
    let unresolved = json!([
        "emit/automatic/pragma.tsx",
        "emit/classic.tsx",
        "emit/decorated.ts",
        "emit/namespaced.ts",
        "emit/native/conditional.ts",
        "emit/native/neutral.ts",
        "emit/native/paired.ts",
        "emit/native/view.tsx",
        "emit/preserve/nullable.ts",
        "emit/preserve/view.tsx",
        "emit/rest.ts",
        "src/ambient.d.ts",
        "src/missing.ts",
        "src/nested.ts",
        "src/shape-values.ts",
        "src/unjudged.ts",
        "strict/kept.ts"
    ]);
    assert_eq!(standalone["unresolvedFiles"], unresolved);
    assert_eq!(derived["unresolvedFiles"], unresolved);
    for expected in standalone["results"].as_array().unwrap() {
        let results = derived["results"].as_array().unwrap();
        let result = results
            .iter()
            .find(|result| result["file"] == expected["file"]);
        assert_eq!(result, Some(expected));
    }
}
