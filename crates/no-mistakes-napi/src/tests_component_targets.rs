#[test]
fn component_targets_call_sites_matches_prepared_reports() {
    let root = fixture_root("symbols-output");
    for file in ["src/Badge.svelte", "src/Card.vue"] {
        let options = json!({"root": root, "file": file, "exportName": "default"});
        let error = call_sites_json_impl(crate::options::test_json_arg(options)).unwrap_err();
        assert_eq!(error.reason, format!(
            "{file}: call-sites does not support Vue or Svelte components. Use dependents to find importers."
        ));
        let prepared = crate::analyze_project::analyze_project_json_impl(json!({
            "root": root,
            "reports": [{"type": "callSites", "file": file, "exportName": "default"}]
        }))
        .unwrap_err();
        assert!(prepared.reason.contains(&error.reason), "{prepared}");
    }
}

#[test]
fn component_targets_symbols_keeps_the_module_in_a_mixed_batch() {
    let options = json!({
        "root": fixture_root("symbols-output"),
        "files": ["src/Badge.svelte", "src/a.mts", "src/Card.vue"]
    });
    let output = symbols_json_impl(crate::options::test_json_arg(options)).unwrap();
    let batch: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(batch["files"][0]["exports"][0]["name"], "alpha");
    let failures = batch["unanalyzed"].as_array().unwrap();
    assert_eq!(failures.len(), 2);
    for failure in failures {
        assert!(failure["reason"]
            .as_str()
            .unwrap()
            .contains("Use dependents to find importers."));
    }
}
