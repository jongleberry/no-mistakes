use super::{analyze_dynamodb_json_impl, dynamodb_budgets_json_impl};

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

#[test]
fn dynamodb_budgets_json_impl_evaluates_saved_metrics() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/dynamodb-access-budgets/fixture/cost-amplification"),
    )
    .display()
    .to_string();
    let raw = serde_json::json!({
        "root": root,
        "metricsPaths": ["metrics/cost.json"],
        "defaultBudget": {
            "maxRequests": 5,
            "maxEvaluatedItems": 500,
            "maxScanToVisibleRatio": 5.0
        }
    })
    .to_string();
    let out = dynamodb_budgets_json_impl(crate::options::test_json_arg(raw)).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(parsed["scenarios"].as_array().unwrap().len(), 4);
    assert!(!parsed["violations"].as_array().unwrap().is_empty());
}

#[test]
fn analyze_dynamodb_go_reads() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/go-native");
    let raw = serde_json::json!({ "root": root }).to_string();
    let out = analyze_dynamodb_json_impl(crate::options::test_json_arg(raw)).unwrap();
    let report: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(report["operationsCount"], 6);
    let file = &report["files"][0];
    assert_eq!(file["language"], "go");
    assert_eq!(file["operations"][1]["limit"]["value"], 10);
    assert_eq!(file["operations"][2]["table"]["status"], "unknown");
    assert_eq!(file["operations"][3]["indexName"]["value"], "missing");
    assert_eq!(
        file["unresolvedSendLines"],
        serde_json::json!([28, 50, 55, 85])
    );
}

#[test]
fn analyze_dynamodb_python_operations() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/python-native");
    let raw = serde_json::json!({ "root": root }).to_string();
    let out = analyze_dynamodb_json_impl(crate::options::test_json_arg(raw)).unwrap();
    let report: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(report["files"].as_array().unwrap().len(), 1);
    let file = &report["files"][0];
    assert_eq!(file["language"], "python");
    assert!(
        report["operationsCount"].as_u64().unwrap() >= 18,
        "{report}"
    );
    assert_eq!(
        file["unresolvedSendLines"],
        serde_json::json!([104, 107, 125, 130, 133]),
        "{file}"
    );
}
