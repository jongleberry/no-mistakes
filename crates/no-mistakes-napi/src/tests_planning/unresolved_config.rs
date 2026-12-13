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

#[test]
fn tests_plan_and_impact_json_report_vitest_factory_initializer_mutation() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/vitest-initializer-mutation/fixture");
    let warned = tests_plan_json_impl(crate::options::test_json_arg(
        json!({
            "framework": "vitest",
            "root": root,
            "changedFiles": ["backend/good.mock.test.mts"]
        })
        .to_string(),
    ))
    .unwrap();
    let warned: serde_json::Value = serde_json::from_str(&warned).unwrap();
    assert_eq!(warned["fallback_triggered"], true, "{warned:#}");
    assert_eq!(
        warned["fallback_reason"],
        "Vitest projects could not be resolved statically"
    );
    assert_eq!(warned["warnings"][0]["type"], "test-config-fallback");
    assert_eq!(warned["warnings"][0]["file"], "vitest.config.mts");
    assert_eq!(warned["warnings"][0]["line"], 6);

    let strict_err = tests_plan_json_impl(crate::options::test_json_arg(
        json!({
            "framework": "vitest",
            "root": root,
            "changedFiles": ["backend/good.mock.test.mts"],
            "unresolvedConfig": "error"
        })
        .to_string(),
    ))
    .unwrap_err();
    assert!(strict_err.reason.contains("vitest.config.mts:6:"), "{strict_err:?}");
    assert!(
        strict_err
            .reason
            .contains("Cannot determine all Vitest projects"),
        "{strict_err:?}"
    );

    let impact = tests_impact_json_impl(crate::options::test_json_arg(
        json!({
            "root": root,
            "entrypoints": ["backend/good.test.mts"]
        })
        .to_string(),
    ))
    .unwrap();
    let impact: serde_json::Value = serde_json::from_str(&impact).unwrap();
    assert_eq!(impact["fallback_triggered"], true, "{impact:#}");
    assert_eq!(impact["warnings"][0]["type"], "test-config-fallback");

    let static_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/vitest-initializer-mutation/static-spread");
    let static_plan = tests_plan_json_impl(crate::options::test_json_arg(
        json!({
            "framework": "vitest",
            "root": static_root,
            "changedFiles": ["backend/good.mock.test.mts"],
            "unresolvedConfig": "error"
        })
        .to_string(),
    ))
    .unwrap();
    let static_plan: serde_json::Value = serde_json::from_str(&static_plan).unwrap();
    assert_eq!(static_plan["fallback_triggered"], false, "{static_plan:#}");
    assert_eq!(static_plan["warnings"], json!([]));
    assert_eq!(
        static_plan["selected_tests"][0]["test_file"],
        "backend/good.mock.test.mts"
    );
}
