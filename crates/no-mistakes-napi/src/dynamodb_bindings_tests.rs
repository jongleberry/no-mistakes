use super::analyze_dynamodb_json_impl;

#[test]
fn analyze_dynamodb_json_impl_returns_structured_facts() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/dynamodb-access-safety/fixture/ts-pass"),
    )
    .display()
    .to_string();
    let raw = serde_json::json!({ "root": root }).to_string();
    let out = analyze_dynamodb_json_impl(crate::options::test_json_arg(raw)).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(parsed["operationsCount"].as_u64().unwrap() >= 3, "{parsed}");
}
