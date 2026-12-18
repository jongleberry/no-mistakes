use super::*;

fn shrink_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-job-timeouts/allow-shrink")
}

fn analyze(extra: serde_json::Value, request: serde_json::Value) -> napi::Result<String> {
    let mut options = json!({
        "root": shrink_dir(),
        "config": shrink_dir().join("head-shrink.yml"),
        "reports": [request],
    });
    options
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    crate::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
        options.to_string(),
    ))
}

#[test]
fn analyze_project_compares_allow_lists_with_the_merge_base_of_a_report_base() {
    let report = json!({"type": "check", "base": "HEAD"});
    let batch: serde_json::Value =
        serde_json::from_str(&analyze(json!({}), report).unwrap()).unwrap();
    assert_eq!(batch["reports"][0]["result"]["rules"], json!([]), "{batch}");
}

#[test]
fn analyze_project_rejects_a_shrink_only_allow_list_without_a_base() {
    let error = analyze(json!({}), json!({"type": "check"})).unwrap_err();
    assert!(
        format!("{error:#}").contains("requires check --base"),
        "{error:#}"
    );
}

#[test]
fn analyze_project_ignores_a_blank_base() {
    let error = analyze(json!({}), json!({"type": "check", "base": "  "})).unwrap_err();
    assert!(
        format!("{error:#}").contains("requires check --base"),
        "{error:#}"
    );
}
