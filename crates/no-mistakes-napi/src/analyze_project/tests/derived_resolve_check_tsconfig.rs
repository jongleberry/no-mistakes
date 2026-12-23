#[test]
fn derived_resolve_check_falls_back_for_an_automatic_invalid_tsconfig() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/codebase-analysis/query-invalid-tsconfig"),
    )
    .display()
    .to_string();
    let output = analyze_project_json_impl(crate::options::test_json_arg(
        json!({"root": root, "reports": [
            {"type":"dependencies","id":"closure","files":["entry.ts"],"relationships":["import-static"]},
            {"type":"resolveCheckDependencies","dependencyReportIds":["closure"]}
        ]}).to_string(),
    ))
    .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&output).unwrap()["reports"][1]["result"]["allResolve"],
        true
    );
}

#[test]
fn derived_resolve_check_honors_an_explicit_tsconfig() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/queries/nested-target-alias"),
    );
    let request = json!({"root": root, "tsconfig":"tsconfig.json", "reports": [
        {"type":"dependencies","id":"closure","files":["nested/src/alias-consumer.ts"],"relationships":["import-static"]},
        {"type":"resolveCheckDependencies","dependencyReportIds":["closure"]}
    ]});
    let derived: Value = serde_json::from_str(
        &analyze_project_json_impl(crate::options::test_json_arg(request.to_string()))
            .unwrap(),
    )
    .unwrap();
    let standalone: Value = serde_json::from_str(&crate::queries::resolve_check_json_impl(crate::options::test_json_arg(json!({"root": root, "tsconfig":"tsconfig.json", "files":["nested/src/alias-consumer.ts"]}).to_string())).unwrap()).unwrap();
    assert_eq!(
        derived["reports"][1]["result"]["results"][0],
        standalone["results"][0]
    );
    assert_eq!(standalone["results"][0]["imports"][0]["status"], "external");
}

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
        value["reports"][0]["result"]["tsconfig_provenance"][0]["config"],
        "tsconfig.json",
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

fn derived_resolve_fact_parity_root() -> String {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/napi/derived-resolve-fact-parity"),
    )
    .display()
    .to_string()
}

fn standalone_resolve_check(root: &str, file: &str) -> napi::Result<String> {
    crate::queries::resolve_check_json_impl(crate::options::test_json_arg(
        json!({ "root": root, "files": [file] }).to_string(),
    ))
}

fn derived_resolve_check(root: &str, file: &str) -> napi::Result<String> {
    analyze_project_json_impl(crate::options::test_json_arg(
        json!({
            "root": root,
            "reports": [
                {
                    "type": "dependencies",
                    "id": "closure",
                    "files": [file],
                    "relationships": ["import-static"]
                },
                { "type": "resolveCheckDependencies", "dependencyReportIds": ["closure"] }
            ]
        })
        .to_string(),
    ))
}

#[test]
fn derived_resolve_check_matches_standalone_for_recoverable_parse_diagnostics() {
    let root = derived_resolve_fact_parity_root();
    let standalone: Value =
        serde_json::from_str(&standalone_resolve_check(&root, "recoverable.ts").unwrap()).unwrap();
    let derived: Value =
        serde_json::from_str(&derived_resolve_check(&root, "recoverable.ts").unwrap()).unwrap();

    assert_eq!(
        derived["reports"][1]["result"]["results"]
            .as_array()
            .unwrap()
            .iter()
            .find(|result| result["file"] == "recoverable.ts")
            .unwrap(),
        &standalone["results"][0]
    );
    assert_eq!(standalone["results"][0]["imports"][0]["status"], "resolved");
}

#[test]
fn derived_resolve_check_tolerates_invalid_utf8_and_propagates_fatal_parse_failures() {
    let root = derived_resolve_fact_parity_root();
    let standalone: Value =
        serde_json::from_str(&standalone_resolve_check(&root, "invalid-utf8.ts").unwrap()).unwrap();
    let derived: Value =
        serde_json::from_str(&derived_resolve_check(&root, "invalid-utf8.ts").unwrap()).unwrap();
    assert_eq!(standalone["allResolve"], true);
    assert_eq!(standalone["results"][0]["file"], "invalid-utf8.ts");
    assert_eq!(standalone["results"][0]["imports"], json!([]));
    assert_eq!(
        derived["reports"][1]["result"]["results"][0],
        standalone["results"][0]
    );

    let standalone = standalone_resolve_check(&root, "fatal.ts").unwrap_err();
    let derived = derived_resolve_check(&root, "fatal.ts").unwrap_err();
    for error in [standalone, derived] {
        assert!(error.reason.contains("failed to parse"), "{error}");
        assert!(error.reason.contains("fatal.ts"), "{error}");
    }
}

include!("derived_resolve_batching.rs");

#[test]
fn derived_workspace_resolve_check_borrows_one_catalog_and_matches_standalone() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/codebase-analysis/workspace-resolve-check/fixture")).display().to_string();
    let standalone = crate::queries::resolve_check_json_impl(crate::options::test_json_arg(
        json!({ "root": root, "files": ["packages/app/entry.mts"], "tsconfig": "tsconfig.json" }).to_string()
    )).unwrap();
    let standalone: Value = serde_json::from_str(&standalone).unwrap();
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let _guard = no_mistakes::diagnostics::InvocationGuard::install(observer.clone());
    let output = analyze_project_json_impl(crate::options::test_json_arg(json!({
        "root": root, "tsconfig": "tsconfig.json", "reports": [
            { "type": "dependencies", "id": "closure", "files": ["packages/app/entry.mts"], "relationships": ["import-static", "import-dynamic", "import-type", "workspace"], "depth": 10, "projection": "paths" },
            { "type": "resolveCheckDependencies", "dependencyReportIds": ["closure"] }
        ]
    }).to_string())).unwrap();
    let value: Value = serde_json::from_str(&output).unwrap();
    let derived = &value["reports"][1]["result"];
    assert_eq!(derived["allResolve"], false);
    assert_eq!(derived["results"].as_array().unwrap().iter().find(|report| report["file"] == "packages/app/entry.mts").unwrap(), &standalone["results"][0]);
    assert_eq!(observer.snapshot().work["workspace.builds"], 1);
    let reads = observer.source_read_snapshot();
    assert!(reads.values().all(|count| *count == 1), "{reads:#?}");
}
