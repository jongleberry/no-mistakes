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

#[test]
fn native_complexity_and_check_reports() {
    let raw = complexity_json_impl(json!({
        "root": metrics_fixture_dir(), "files": ["Branch.cs", "Branch.swift"]
    }))
    .unwrap();
    let report: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(report["filesAnalyzed"], 2);
    let functions = report["functions"].as_array().unwrap();
    for (name, score) in [("Branch::Pick", 3), ("pick", 4)] {
        assert!(functions
            .iter()
            .any(|f| f["name"] == name && f["complexity"] == score));
    }
    for rule in ["complexity", "crap"] {
        let root = no_mistakes::test_support::rule_fixture_root(rule).join("native");
        let raw =
            crate::check_json_impl(crate::options::test_json_arg(json!({"root":root}))).unwrap();
        let check: serde_json::Value = serde_json::from_str(&raw).unwrap();
        for file in ["src/Branch.cs", "src/Branch.swift"] {
            assert!(
                check["rules"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|f| f["rule"] == rule && f["file"] == file),
                "{check}"
            );
        }
        #[cfg(feature = "test-instrumentation")]
        {
            let raw = crate::analyze_project_json_impl(crate::options::test_json_arg(json!({
                "root": root, "reports": [{"type":"check"}]
            })))
            .unwrap();
            let project: serde_json::Value = serde_json::from_str(&raw).unwrap();
            assert_eq!(project["reports"][0]["result"], check);
        }
    }
}
