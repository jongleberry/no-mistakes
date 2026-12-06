use super::*;

#[test]
fn analyze_project_preserves_executor_warning_parity_with_standalone_check() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/check/postgres-executor-names"),
    );
    for (config, warning_key) in [
        ("warning-only.yml", Some("executorNames")),
        ("exclude-unused.yml", Some("excludeExecutorNames")),
        ("exclude-unimported.yml", Some("excludeExecutorNames")),
        ("exclude-defaults.yml", None),
        ("null-import.yml", None),
    ] {
        let options = json!({ "root": root, "config": root.join(config) });
        let expected: Value = serde_json::from_str(
            &crate::check_json_impl(crate::options::test_json_arg(options.to_string())).unwrap(),
        )
        .unwrap();
        let mut options = options;
        options["reports"] = json!([{ "type": "check" }]);
        let project: Value =
            serde_json::from_str(&analyze_project_value_impl(options).unwrap()).unwrap();
        let report = &project["reports"][0]["result"];
        assert_eq!(report, &expected, "{config}: {project}");
        if let Some(key) = warning_key {
            assert!(
                report["warnings"].to_string().contains(key),
                "{config}: {report}"
            );
        } else {
            assert_eq!(report["warnings"], json!([]), "{config}: {report}");
        }
    }
}

#[test]
fn analyze_project_and_standalone_check_share_catalog_options() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/fixture");
    let standalone = json!({
        "root": root,
        "config": root.join("saved.yml"),
        "catalogConflicts": "error",
        "catalogConflictTreatment": "both"
    });
    let expected: Value = serde_json::from_str(
        &crate::check_json_impl(crate::options::test_json_arg(standalone)).unwrap(),
    )
    .unwrap();
    let batched: Value = serde_json::from_str(&analyze_project_value_impl(json!({
        "root": root,
        "config": root.join("saved.yml"),
        "reports": [{ "type": "check", "catalogConflicts": "error", "catalogConflictTreatment": "both" }]
    })).unwrap()).unwrap();
    let report = &batched["reports"][0]["result"];
    assert_eq!(report, &expected);
    assert!(report["warnings"][0]
        .as_str()
        .unwrap()
        .starts_with("Error: PostgreSQL catalog conflict"));
    let findings = report["rules"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|rule| rule["message"].as_str().unwrap().starts_with("[database]")));
    assert!(findings
        .iter()
        .any(|rule| rule["message"].as_str().unwrap().starts_with("[sql]")));
}
