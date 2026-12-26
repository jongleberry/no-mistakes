use super::*;
use crate::analyze_project::analyze_project_json_impl;
use serde_json::json;

#[test]
fn analyze_project_reverse_queries_honor_request_config() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/napi/analyze-project-skipped-custom-config"),
    );
    let reports = json!([
        { "type": "dependents", "files": ["src/config.ts"] },
        { "type": "callSites", "file": "src/config.ts", "exportName": "loadConfig" },
        { "type": "importers", "file": "src/config.ts" },
        { "type": "exportsOf", "file": "src/config.ts" },
        { "type": "deadExports", "file": "src/config.ts" }
    ]);
    let run_with_config = |config: &str| {
        let raw = analyze_project_json_impl(crate::options::test_json_arg(
            json!({ "root": root, "config": config, "reports": reports }).to_string(),
        ))
        .expect("analyzeProject with explicit config should succeed");
        serde_json::from_str::<Value>(&raw).expect("valid JSON")
    };

    let excluded = run_with_config("custom.yml");
    for (index, label) in [
        "dependents",
        "callSites",
        "importers",
        "exportsOf",
        "deadExports",
    ]
    .into_iter()
    .enumerate()
    {
        let result = &excluded["reports"][index]["result"];
        assert!(
            !result.to_string().contains("src/dist/helper.ts"),
            "{label} with custom.yml must exclude src/dist/helper.ts: {result}"
        );
        assert!(
            !result.to_string().contains("build-output-imports-skipped"),
            "{label} with custom.yml must not blame followBuildOutput: {result}"
        );
    }
    assert_eq!(excluded["reports"][4]["result"]["anyDead"], true);

    let default_cfg = run_with_config("default.yml");
    for (index, label) in [
        "dependents",
        "callSites",
        "importers",
        "exportsOf",
        "deadExports",
    ]
    .into_iter()
    .enumerate()
    {
        let result = &default_cfg["reports"][index]["result"];
        assert!(
            !result.to_string().contains("src/dist/helper.ts"),
            "{label} with default.yml must exclude src/dist/helper.ts: {result}"
        );
        assert!(
            result.to_string().contains("build-output-imports-skipped"),
            "{label} with default.yml must report build-output-imports-skipped: {result}"
        );
    }
    assert_eq!(default_cfg["reports"][4]["result"]["anyDead"], true);

    let allowed = run_with_config("allow.yml");
    for (index, label) in ["dependents", "callSites", "importers", "exportsOf"]
        .into_iter()
        .enumerate()
    {
        let result = &allowed["reports"][index]["result"];
        assert!(
            result.to_string().contains("src/dist/helper.ts"),
            "{label} with allow.yml must include src/dist/helper.ts: {result}"
        );
        assert!(
            !result.to_string().contains("build-output-imports-skipped"),
            "{label} with allow.yml must not emit build-output-imports-skipped: {result}"
        );
    }
    assert_eq!(allowed["reports"][4]["result"]["anyDead"], false);

    let invalid_root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/imported-skipped-files-invalid-follow-build-output/fixture"),
    );
    let err = analyze_project_json_impl(crate::options::test_json_arg(
        json!({
            "root": invalid_root,
            "reports": [{ "type": "dependents", "files": ["src/config.ts"] }]
        })
        .to_string(),
    ))
    .expect_err("invalid followBuildOutput must reject analyzeProject");
    assert!(
        err.reason.contains("followBuildOutput") || err.reason.contains("boolean"),
        "{}",
        err.reason
    );
}
