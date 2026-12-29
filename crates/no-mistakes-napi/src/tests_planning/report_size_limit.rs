#[test]
fn tests_plan_json_rejects_null_report_size_limit() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/test-plan/report-size");
    let error = tests_plan_json_impl(json!({
        "root": root,
        "framework": "vitest",
        "changedFiles": ["shared.ts"],
        "reportSizeLimit": null
    }))
    .unwrap_err();

    assert!(error.reason.contains("reportSizeLimit"), "{error}");
    assert!(error.reason.contains("finite"), "{error}");
}

#[test]
fn analyze_project_rejects_null_report_size_limit_for_tests_plan() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/test-plan/report-size");
    let error = crate::analyze_project::analyze_project_json_impl(json!({
        "root": root,
        "reports": [{
            "type": "testsPlan",
            "framework": "vitest",
            "changedFiles": ["shared.ts"],
            "reportSizeLimit": null
        }]
    }))
    .unwrap_err();

    assert!(error.reason.contains("reportSizeLimit"), "{error}");
    assert!(error.reason.contains("finite"), "{error}");
}
