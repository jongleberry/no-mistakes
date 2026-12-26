// Included into napi_api::tests; shares the existing prepared public API helpers.

#[test]
fn effects_json_preserves_computed_key_frequency_guards() {
    for (name, expected) in [
        ("default-computed-arrow", 0),
        ("default-computed-function", 0),
        ("default-computed-method", 0),
        ("default-computed-class", 0),
        ("default-computed-parameter", 0),
        ("default-computed-key", 1),
        ("default-computed-class-key", 1),
        ("default-computed-restored", 1),
        ("module-computed-arrow", 0),
    ] {
        let options = json!({
            "root": fixture_root("inline-member-precision"),
            "kind": "cache", "entry": format!("src/{name}.mts")
        })
        .to_string();
        let output = effects_json_impl(crate::options::test_json_arg(options)).unwrap();
        let report: serde_json::Value = serde_json::from_str(&output).unwrap();
        let sites = report["callSites"].as_array().unwrap();
        assert_eq!(sites.len(), expected, "{name}: {report}");
        assert!(sites.iter().all(|site| site["callee"] == "primary.get"));
    }
}

#[test]
fn computed_created_require_diagnostics_match_cli_and_napi() {
    use no_mistakes::codebase::queries::{importers, ImportersArgs};
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/importers/computed-created-require");
    let fixture = no_mistakes::test_support::materialize_saved_fixture(&source);
    let root = no_mistakes::codebase::ts_resolver::normalize_path(fixture.path());
    let cli = importers::run_json(ImportersArgs {
        file: "app/target.mts".into(),
        tests: false,
        root: Some(root.clone()),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    let napi = importers_json_impl(
        crate::options::test_json_arg(
            json!({ "file": "app/target.mts", "root": root }).to_string(),
        ),
    )
    .unwrap();
    let cli: serde_json::Value = serde_json::from_str(&cli).unwrap();
    let napi: serde_json::Value = serde_json::from_str(&napi).unwrap();
    assert_eq!(napi, cli);
    assert_eq!(napi["directImporters"], json!(["app/literal.mts"]));
    assert_eq!(napi["partial"], true);
    assert_eq!(
        napi["incompleteFiles"][0],
        json!({
            "file": "app/computed.mts",
            "reason": "computed-created-require",
            "message": "Reverse results may omit a createRequire target because the specifier is computed or the loader base is unknown",
        })
    );
}
