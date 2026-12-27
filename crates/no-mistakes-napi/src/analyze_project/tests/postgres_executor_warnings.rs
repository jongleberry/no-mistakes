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
        (
            "null-import.yml",
            Some("postgres-no-generated-column-writes: options.include"),
        ),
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
    assert_eq!(findings.len(), 2);
    assert_eq!(findings[0]["file"], "01_accounts.sql");
    assert_eq!(findings[0]["line"], 3);
    assert_eq!(findings[0]["target"], "column:accounts.sqlName");
    assert_eq!(findings[1]["file"], "01_accounts.sql");
    assert_eq!(findings[1]["line"], 5);
    assert_eq!(findings[1]["target"], "column:account_archive.archiveName");
}

#[test]
fn analyze_project_keeps_catalog_failures_local_to_the_reporting_item() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/fixture");
    let options = json!({
        "root": root,
        "config": root.join("saved.yml"),
        "reports": [
            { "type": "check", "catalogConflicts": "error" },
            { "type": "check", "catalogConflicts": "warn" }
        ]
    });
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .unwrap();
    let output = pool
        .install(|| analyze_project_value_impl(options))
        .unwrap();
    let batch: Value = serde_json::from_str(&output).unwrap();
    let error_report = &batch["reports"][0]["result"];
    let warn_report = &batch["reports"][1]["result"];
    let failures = error_report["incomplete"].as_array().unwrap();
    assert_eq!(failures.len(), 1, "{error_report}");
    assert_eq!(failures[0]["consumer"], "rules");
    assert!(failures[0]["message"]
        .as_str()
        .unwrap()
        .starts_with("Error: PostgreSQL catalog conflict"));
    assert!(warn_report.get("incomplete").is_none(), "{warn_report}");
    assert!(warn_report["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|warning| warning
            .as_str()
            .unwrap()
            .starts_with("PostgreSQL catalog conflict")));
}
