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

#[test]
fn tests_plan_json_rejects_direct_test_owner_with_unresolved_config() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/unresolved-config");
    let error = tests_plan_json_impl(crate::options::test_json_arg(
        json!({
            "framework": "vitest",
            "root": root,
            "changedFiles": ["unit/setup.ts"],
            "directTestOwner": true,
            "unresolvedConfig": "error"
        })
        .to_string(),
    ))
    .unwrap_err();
    assert!(
        error
            .reason
            .contains("directTestOwner conflicts with unresolvedConfig"),
        "{error:?}"
    );
}
