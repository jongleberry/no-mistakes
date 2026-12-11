#[test]
fn tests_plan_json_selects_by_json_asset_keys() {
    let fixture_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/json-asset-keys");
    let fixture = no_mistakes::test_support::materialize_saved_fixture(&fixture_path);
    let diff = std::fs::read_to_string(fixture.path().join("edit.diff")).unwrap();
    let output = tests_plan_json_impl(crate::options::test_json_arg(
        json!({ "root": fixture.path(), "framework": "vitest", "diff": diff }).to_string(),
    ))
    .unwrap();
    let plan: serde_json::Value = serde_json::from_str(&output).unwrap();
    let tests = plan["selected_tests"].as_array().unwrap();
    assert_eq!(tests.len(), 1, "{plan:#}");
    assert_eq!(tests[0]["test_file"], "harbor.test.ts");
    assert_eq!(
        tests[0]["reasons"][0]["via_details"][0],
        json!({ "type": "json-asset-key", "keys": ["harbor.title"] }),
    );
}

#[test]
fn tests_plan_json_asset_fallback_matches_policy_disabled() {
    let fixture_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/json-asset-bindings/scoped");
    let fixture = no_mistakes::test_support::materialize_saved_fixture(&fixture_path);
    let diff = std::fs::read_to_string(fixture.path().join("phrases.diff")).unwrap();
    let plan = |config| {
        let output = tests_plan_json_impl(crate::options::test_json_arg(
            json!({ "root": fixture.path(), "framework": "vitest", "diff": diff, "config": config }).to_string(),
        ))
        .unwrap();
        serde_json::from_str::<serde_json::Value>(&output).unwrap()
    };
    let enabled = plan(".no-mistakes.yml");
    let disabled = plan("disabled.no-mistakes.yml");
    assert_eq!(enabled["selected_tests"], disabled["selected_tests"]);
    assert_eq!(enabled["selected_tests"].as_array().unwrap().len(), 2);
    assert_eq!(enabled["warnings"][0]["type"], "json-asset-key-fallback");
}
