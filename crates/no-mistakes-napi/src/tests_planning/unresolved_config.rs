#[test]
fn tests_plan_json_rejects_unresolved_config_fallback() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/unresolved-config");
    let error = tests_plan_json_impl(crate::options::test_json_arg(
        json!({
            "framework": "vitest",
            "root": root,
            "changedFiles": ["unit/setup.ts"],
            "unresolvedConfig": "error"
        })
        .to_string(),
    ))
    .unwrap_err();
    assert!(error.reason.contains("vitest.config.ts:14:"), "{error:?}");
    assert!(error.reason.contains("readSetupFiles()"), "{error:?}");
}
