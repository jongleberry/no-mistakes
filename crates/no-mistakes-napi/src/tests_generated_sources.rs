use serde_json::json;
use std::path::PathBuf;

fn generated_fixture(name: &str) -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/generated-sources")
        .join(name)
        .to_string_lossy()
        .into_owned()
}

#[test]
fn generated_sources_napi_parity() {
    let openapi = generated_fixture("openapi");
    let deps_out = crate::codebase::dependents_json_impl(crate::options::test_json_arg(
        json!({
            "root": openapi,
            "files": ["api.yaml"],
        })
        .to_string(),
    ))
    .unwrap();
    let deps: serde_json::Value = serde_json::from_str(&deps_out).unwrap();
    let paths: Vec<&str> = deps["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["path"].as_str())
        .collect();
    assert!(paths.contains(&"client.d.ts"), "{deps}");
    assert!(paths.contains(&"menu.test.ts"), "{deps}");

    let plan_out = crate::cli_parity::tests_plan_json_impl(crate::options::test_json_arg(
        json!({
            "root": openapi,
            "framework": "vitest",
            "changedFiles": ["api.yaml"],
        })
        .to_string(),
    ))
    .unwrap();
    let plan: serde_json::Value = serde_json::from_str(&plan_out).unwrap();
    assert!(
        plan["unaccounted_changed_files"].is_null(),
        "expected no unaccounted changed files: {plan}"
    );
    assert_eq!(plan["fallback_triggered"], true, "{plan}");
    assert!(
        plan["fallback_reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("Selected 1 of 1 test")),
        "{plan}"
    );

    let protobuf = generated_fixture("protobuf");
    let dead_out = crate::queries::dead_exports_json_impl(crate::options::test_json_arg(
        json!({
            "root": protobuf,
            "file": "gen/cup_pb.ts",
        })
        .to_string(),
    ))
    .unwrap();
    let dead: serde_json::Value = serde_json::from_str(&dead_out).unwrap();
    assert_eq!(dead["generated"], true);
    assert_eq!(dead["anyDead"], true);
    for row in dead["results"].as_array().unwrap() {
        assert_eq!(row["generated"], true, "{row}");
    }
}
