use super::*;

fn project(name: &str) -> PathBuf {
    repo_fixture(&["fixtures", "napi", "analyze-project-config-demand", name])
}

#[test]
fn config_independent_reports_match_standalone_alone_and_together() {
    let symbols = json!({"type": "symbols", "files": ["fern.ts"]});
    let importers = json!({"type": "importers", "file": "fern.ts"});
    for name in ["clean", "malformed"] {
        let root = project(name);
        let listed = parse_json(
            crate::symbols_json_impl(json!({"root": root, "files": ["fern.ts"]})).unwrap(),
        );
        let readers = parse_json(
            crate::queries::importers_json_impl(json!({"root": root, "file": "fern.ts"})).unwrap(),
        );
        assert_eq!(listed["files"][0]["exports"][0]["name"], "fern");
        assert_eq!(readers["directImporters"], json!(["moss.ts"]));
        let batch = |reports: Value| {
            report_results(
                &analyze_project_json_impl(json!({"root": root, "reports": reports})).unwrap(),
            )
        };
        assert_eq!(batch(json!([symbols])), std::slice::from_ref(&listed));
        assert_eq!(batch(json!([importers])), std::slice::from_ref(&readers));
        assert_eq!(batch(json!([symbols, importers])), [listed, readers]);
    }
}

#[test]
fn source_queries_share_preparation_without_loading_project_yaml() {
    let root = project("malformed");
    let calls = ordinary_call_sites(&root, "fern.ts", "fern");
    let imports = parse_json(
        crate::import_usages_json_impl(json!({"root": root, "files": ["moss.ts"]})).unwrap(),
    );
    let (reports, observer) = observed_call_batch(
        &root,
        json!([
            {"type": "importUsages", "files": ["moss.ts"]},
            {"type": "callSites", "file": "fern.ts", "exportName": "fern"}
        ]),
    );
    assert_eq!(reports, [imports, calls]);
    // The shared counter also includes the resolver's tsconfig lookup.
    assert_eq!(observer.snapshot().work["manifest.requests"], 1);
    assert_call_batch_work(&observer, 2);
}

#[test]
fn explicit_config_and_config_consumers_still_reject_malformed_yaml() {
    let root = project("malformed");
    let symbols = json!({"type": "symbols", "files": ["fern.ts"]});
    for request in [
        json!({"type": "dependencies", "files": ["moss.ts"]}),
        json!({"type": "symbols", "files": ["fern.ts"], "mode": "signature-impact", "symbol": "fern"}),
        json!({"type": "importers", "file": "fern.ts", "tests": true}),
        json!({"type": "symbols", "files": ["fern.rs"]}),
        json!({"type": "deadExports", "file": "fern.rs"}),
        json!({"type": "callSites", "file": "fern.rs", "exportName": "fern"}),
    ] {
        let error = analyze_project_json_impl(json!({"root": root, "reports": [symbols, request]}))
            .unwrap_err();
        assert!(
            error.reason.contains("failed to parse"),
            "{request}: {error}"
        );
    }
    let error = analyze_project_json_impl(json!({
        "root": root, "config": ".no-mistakes.yml", "reports": [symbols]
    }))
    .unwrap_err();
    assert!(error.reason.contains("failed to parse"), "{error}");
}

#[test]
fn source_policy_batch_is_independent_of_report_order() {
    let root = repo_fixture(&[
        "test-cases",
        "codebase-analysis",
        "source-policy",
        "fixture",
    ]);
    let limited = json!({"type": "dependencies", "files": ["large.ts"]});
    let unlimited =
        json!({"type": "dependencies", "files": ["large.ts"], "config": "unlimited.yml"});
    let (results, _) = observed_call_batch(
        &root,
        json!([limited, unlimited, {"type": "serverRoutes"}, {"type": "importUsages", "files": ["large.ts"]}]),
    );
    assert_eq!(results[0]["files"], json!([]));
    assert_eq!(results[1]["files"][0]["path"], "helper.ts");
    assert!(results[2]["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["file"] == "large.ts"));
    assert_eq!(results[3]["warnings"][0]["path"], "large.ts");
    let (reverse, _) = observed_call_batch(&root, json!([unlimited, limited]));
    assert_eq!(reverse, [results[1].clone(), results[0].clone()]);
}
