#[test]
fn native_test_rules_run_through_napi_check() {
    for (rel, config) in [
        ("test-cases/rules/test-no-skips/fixture", ".no-mistakes.yml"),
        (
            "test-cases/rules/test-no-duplicate-bodies/native",
            ".no-mistakes.yml",
        ),
        (
            "test-cases/rules/test-no-live-repository-scan/native",
            "go.yml",
        ),
        (
            "test-cases/rules/test-no-live-repository-scan/native",
            "csharp.yml",
        ),
        (
            "test-cases/rules/test-no-live-repository-scan/native",
            "swift.yml",
        ),
        (
            "test-cases/rules/test-no-retries/fixture/native",
            ".no-mistakes.yml",
        ),
    ] {
        let repo = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf();
        let root = no_mistakes::codebase::ts_resolver::normalize_path(&repo.join(rel));
        let report: serde_json::Value = serde_json::from_str(
            &crate::check_json_impl(serde_json::json!({
                "root": &root,
                "config": root.join(config),
            }))
            .unwrap(),
        )
        .unwrap();
        let rules = report["rules"].as_array().expect("rules array");
        assert!(
            !rules.is_empty(),
            "expected findings for {rel}/{config}: {report}"
        );
    }
}
