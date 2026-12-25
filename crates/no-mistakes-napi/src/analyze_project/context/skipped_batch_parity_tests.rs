use super::*;
use crate::analyze_project::analyze_project_json_impl;
use serde_json::json;

fn run(root: &PathBuf, reports: Value) -> Value {
    let raw = analyze_project_json_impl(crate::options::test_json_arg(
        json!({ "root": root, "reports": reports }).to_string(),
    ))
    .expect("analyzeProject should succeed");
    serde_json::from_str(&raw).expect("valid analyzeProject JSON")
}

#[test]
fn non_admitting_reports_match_standalone_when_batched_with_dependents() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/napi/analyze-project-skipped-batch-parity"),
    );
    let dependents = json!({ "type": "dependents", "files": ["src/widget.tsx"] });
    let dependents_alone = run(&root, json!([dependents]))["reports"][0]["result"].clone();
    assert!(
        dependents_alone
            .to_string()
            .contains("src/fixtures/panel.tsx"),
        "expected dependents to admit src/fixtures/panel.tsx: {dependents_alone}"
    );

    for report in [
        json!({ "type": "rscCallers", "component": "src/widget.tsx" }),
        json!({ "type": "reactAnalyze", "targets": ["src/page.tsx"] }),
        json!({ "type": "reactCheck", "targets": ["src/page.tsx"] }),
        json!({ "type": "reactUsages", "target": "src/widget.tsx", "targets": ["src/page.tsx"] }),
        json!({ "type": "symbols", "files": ["src/page.tsx"], "mode": "list", "include": "both" }),
        json!({ "type": "symbols", "files": ["src/widget.tsx"], "mode": "signature-impact", "symbol": "read" }),
    ] {
        let label = report["type"].as_str().unwrap().to_owned();
        let alone = run(&root, json!([report]))["reports"][0]["result"].clone();
        let batch = run(&root, json!([report, dependents]));
        assert_eq!(
            batch["reports"][0]["result"], alone,
            "{label}: alone vs batch"
        );
        assert_eq!(
            batch["reports"][1]["result"], dependents_alone,
            "{label}: dependents"
        );
        if label == "rscCallers" {
            assert!(
                !alone.to_string().contains("src/fixtures/panel.tsx"),
                "rscCallers must exclude skipped-folder files: {alone}"
            );
        }
    }
}

#[test]
fn resolve_check_dependencies_drops_admitted_skipped_files() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/imported-skipped-files/fixture"),
    );
    let value = run(
        &root,
        json!([
            {
                "type": "dependencies",
                "id": "closure",
                "files": ["src/cli.ts"],
                "relationships": ["import"]
            },
            { "type": "resolveCheckDependencies", "dependencyReportIds": ["closure"] }
        ]),
    );
    let dep_files: Vec<&str> = value["reports"][0]["result"]["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["path"].as_str())
        .collect();
    assert!(dep_files.contains(&"src/build/index.ts"), "{dep_files:?}");
    assert!(dep_files.contains(&"src/config.ts"), "{dep_files:?}");

    let checked_files: Vec<&str> = value["reports"][1]["result"]["results"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["file"].as_str())
        .collect();
    assert_eq!(checked_files, vec!["src/cli.ts", "src/config.ts"]);
}

#[test]
fn resolve_check_dependencies_checks_imported_files_outside_candidate_bounds() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/napi/resolve-check-dependencies-candidate-bounds"),
    );
    let value = run(
        &root,
        json!([
            {
                "type": "dependencies",
                "id": "closure",
                "files": ["web/src/app.ts"],
                "relationships": ["import"],
                "candidateInclude": ["web/**"]
            },
            { "type": "resolveCheckDependencies", "dependencyReportIds": ["closure"] }
        ]),
    );
    let dep_files: Vec<&str> = value["reports"][0]["result"]["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["path"].as_str())
        .collect();
    assert!(
        dep_files.contains(&"packages/ui/src/widget.ts"),
        "{dep_files:?}"
    );

    let resolve = &value["reports"][1]["result"];
    assert_eq!(resolve["allResolve"], false, "{resolve}");
    let widget = resolve["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["file"] == "packages/ui/src/widget.ts")
        .expect("packages/ui/src/widget.ts must be checked");
    assert!(
        widget.to_string().contains("./does-not-exist"),
        "expected unresolved ./does-not-exist in {widget}"
    );
}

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
    }
    assert_eq!(excluded["reports"][4]["result"]["anyDead"], true);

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
    }
    assert_eq!(allowed["reports"][4]["result"]["anyDead"], false);
}
