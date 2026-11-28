use super::complexity_json_impl;
use serde_json::json;
use std::path::Path;

fn metrics_fixture_dir() -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/metrics/complexity")
        .canonicalize()
        .expect("canonicalize metrics fixture dir")
        .to_string_lossy()
        .into_owned()
}

#[test]
fn complexity_json_reports_ts_and_rust_functions_and_optional_chaining_toggle() {
    let root = metrics_fixture_dir();
    let raw = complexity_json_impl(json!({
        "root": root,
        "files": ["ts_optional_chaining.ts", "rust_decision_points.rs"],
        "countOptionalChaining": false
    }))
    .unwrap();
    let report: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(report["filesAnalyzed"], 2);
    assert_eq!(report["unanalyzable"], json!([]));
    let functions = report["functions"].as_array().unwrap();
    assert!(functions
        .iter()
        .any(|f| f["file"] == "ts_optional_chaining.ts"
            && f["name"] == "readNested"
            && f["complexity"] == 2));
    assert!(functions
        .iter()
        .any(|f| f["file"] == "rust_decision_points.rs"
            && f["name"] == "match_arms_and_guards"
            && f["complexity"] == 5));

    let raw_on = complexity_json_impl(json!({
        "root": root,
        "files": ["ts_optional_chaining.ts"],
        "countOptionalChaining": true
    }))
    .unwrap();
    let report_on: serde_json::Value = serde_json::from_str(&raw_on).unwrap();
    let functions_on = report_on["functions"].as_array().unwrap();
    assert!(functions_on
        .iter()
        .any(|f| f["name"] == "readNested" && f["complexity"] == 5));
}

#[test]
fn complexity_json_surfaces_unanalyzable_rust_file_without_aborting_other_files() {
    let root = metrics_fixture_dir();
    let raw = complexity_json_impl(json!({
        "root": root,
        "files": ["rust_malformed.rs", "ts_decision_points.ts"]
    }))
    .unwrap();
    let report: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(report["filesAnalyzed"], 1);
    assert_eq!(report["unanalyzable"].as_array().unwrap().len(), 1);
    assert_eq!(report["unanalyzable"][0]["file"], "rust_malformed.rs");

    assert!(complexity_json_impl(json!({ "unknownField": true })).is_err());
    assert!(complexity_json_impl(json!({ "root": "/nonexistent-complexity-root-4854" })).is_err());
}
