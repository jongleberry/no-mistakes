#[path = "../../../../no-mistakes-cli/tests/common/allow_shrink_repo.rs"]
mod allow_shrink_repo;

use super::*;
use serde_json::json;

fn shrink_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-job-timeouts/allow-shrink")
}

fn analyze(config: std::path::PathBuf, request: serde_json::Value) -> napi::Result<String> {
    let options = json!({
        "root": config.parent().unwrap(),
        "config": config,
        "reports": [request],
    });
    crate::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
        options.to_string(),
    ))
}

#[test]
fn analyze_project_compares_allow_lists_with_the_merge_base_of_a_report_base() {
    let repo = allow_shrink_repo::committed_configs(&["base-raised.yml", "head-raised.yml"]);
    let root = repo.path().canonicalize().unwrap();
    let config = root.join(".no-mistakes.yml");
    let report = json!({"type": "check", "base": "HEAD~1"});
    let batch: serde_json::Value =
        serde_json::from_str(&analyze(config.clone(), report).unwrap()).unwrap();
    let options = json!({"root": root, "config": config, "base": "HEAD~1"});
    let standalone: serde_json::Value = serde_json::from_str(
        &crate::check_json_impl(crate::options::test_json_arg(options.to_string())).unwrap(),
    )
    .unwrap();
    let result = &batch["reports"][0]["result"];
    assert_eq!(result["rules"][0]["target"], "a.yml#x");
    assert!(result["rules"][0]["message"]
        .as_str()
        .unwrap()
        .contains("raised maxMinutes from 20 to 25"));
    assert_eq!(result, &standalone);
}

#[test]
fn analyze_project_rejects_a_shrink_only_allow_list_without_a_base() {
    let error = analyze(
        shrink_dir().join("head-shrink.yml"),
        json!({"type": "check"}),
    )
    .unwrap_err();
    assert!(
        format!("{error:#}").contains("requires check --base"),
        "{error:#}"
    );
}

#[test]
fn analyze_project_ignores_a_blank_base() {
    let error = analyze(
        shrink_dir().join("head-shrink.yml"),
        json!({"type": "check", "base": "  "}),
    )
    .unwrap_err();
    assert!(
        format!("{error:#}").contains("requires check --base"),
        "{error:#}"
    );
}

fn prepared_base(request: serde_json::Value) -> Option<String> {
    let options: AnalyzeProjectOptions = serde_json::from_value(json!({
        "root": shrink_dir(),
        "reports": [request]
    }))
    .unwrap();
    requested_check_preparation(&options, None).unwrap().base
}

#[test]
fn check_preparation_keeps_a_base_and_drops_a_blank_or_absent_one() {
    assert_eq!(
        prepared_base(json!({"type": "check", "base": "origin/main"})),
        Some("origin/main".to_string())
    );
    assert_eq!(prepared_base(json!({"type": "check", "base": " "})), None);
    assert_eq!(prepared_base(json!({"type": "check"})), None);
    assert_eq!(prepared_base(json!({"type": "symbols"})), None);
}

#[test]
fn check_only_project_preserves_scoped_export_reads() {
    let config = no_mistakes::codebase::ts_resolver::normalize_path(
        &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/test-correspondence/reexports/scoped.yml"),
    );
    let project: serde_json::Value =
        serde_json::from_str(&analyze(config, json!({"type": "check"})).unwrap()).unwrap();
    let report = &project["reports"][0]["result"];
    assert_eq!(report["rules"], json!([]), "{project}");
    assert!(report.get("incomplete").is_none(), "{project}");
    assert_eq!(report["warnings"], json!([]), "{project}");
}
