use serde_json::{json, Value};
use std::path::PathBuf;

#[test]
fn suppression_index_keeps_check_and_analyze_project_reports_identical() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/forbidden-calls/suppression-index/fixture");
    let standalone: Value = serde_json::from_str(
        &super::check_json_impl(crate::options::test_json_arg(
            json!({"root": root, "includeSuppressed": true}).to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    let aggregate: Value = serde_json::from_str(
        &super::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
            json!({"root": root, "reports": [{"type": "check", "includeSuppressed": true}]})
                .to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(standalone["rules"].as_array().unwrap().len(), 2);
    assert_eq!(standalone["suppressed"].as_array().unwrap().len(), 3);
    assert_eq!(aggregate["reports"][0]["result"], standalone);
}

#[test]
fn crap_rule_uses_the_same_report_in_check_and_analyze_project() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/crap/fixture/project");
    let check: Value = serde_json::from_str(
        &super::check_json_impl(crate::options::test_json_arg(
            json!({"root": root, "includeSuppressed": true}).to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    let aggregate: Value = serde_json::from_str(
        &super::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
            json!({"root": root, "reports": [{"type": "check", "includeSuppressed": true}]})
                .to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    let findings = check["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{check}");
    assert_eq!(findings[0]["rule"], "crap");
    assert_eq!(findings[0]["target"], "deliveryFee");
    assert_eq!(aggregate["reports"][0]["result"], check);
}

#[test]
fn duplication_rule_check_and_project_reports_match() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/duplication/fixture/project");
    let checked: Value = serde_json::from_str(
        &super::check_json_impl(crate::options::test_json_arg(
            json!({"root": root}).to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    let project: Value = serde_json::from_str(
        &super::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
            json!({"root": root, "reports": [{"type": "check"}]}).to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert!(checked["rules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|finding| finding["rule"] == "duplication"));
    assert_eq!(project["reports"][0]["result"], checked);
}

#[test]
fn rust_duplication_rule_check_and_project_reports_match() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/duplication/fixture/languages/rust");
    let checked: Value = serde_json::from_str(
        &super::check_json_impl(crate::options::test_json_arg(
            json!({"root": root}).to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    let project: Value = serde_json::from_str(
        &super::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
            json!({"root": root, "reports": [{"type": "check"}]}).to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert!(checked["rules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|finding| finding["rule"] == "duplication" && finding["file"] == "src/clone.rs"));
    assert_eq!(project["reports"][0]["result"], checked);
}
