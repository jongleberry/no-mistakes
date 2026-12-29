use serde_json::json;
use std::path::PathBuf;

#[test]
fn check_only_project_preserves_scoped_export_reads() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/test-correspondence/reexports"),
    );
    let options = json!({
        "root": root,
        "config": root.join("scoped.yml"),
        "reports": [{"type": "check"}]
    });
    let project = crate::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
        options.to_string(),
    ))
    .unwrap();
    let project: serde_json::Value = serde_json::from_str(&project).unwrap();
    let report = &project["reports"][0]["result"];
    assert_eq!(report["rules"], json!([]), "{project}");
    assert!(report.get("incomplete").is_none(), "{project}");
    assert_eq!(report["warnings"], json!([]), "{project}");
}
