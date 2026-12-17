use super::*;

#[test]
fn string_option_rejects_non_string_values() {
    let request: AnalyzeReportRequest = serde_json::from_value(serde_json::json!({
        "type": "symbols",
        "root": 1
    }))
    .unwrap();

    assert_eq!(
        string_option(&request, "root").unwrap_err().to_string(),
        "root must be a string"
    );
}

#[test]
fn distinct_check_bases_use_distinct_scope_keys() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/simple/fixture");
    let prepared: AnalyzeProjectOptions = serde_json::from_value(serde_json::json!({
        "root": root,
        "reports": [
            {"type": "check", "base": "HEAD"},
            {"type": "check", "base": "HEAD~1"},
            {"type": "check", "base": "  "}
        ]
    }))
    .unwrap();
    let head = effective_scope(&prepared.reports[0], &prepared).unwrap();
    let parent = effective_scope(&prepared.reports[1], &prepared).unwrap();
    let blank = effective_scope(&prepared.reports[2], &prepared).unwrap();
    assert_eq!(head.key.base.as_deref(), Some("HEAD"));
    assert_eq!(parent.key.base.as_deref(), Some("HEAD~1"));
    assert_eq!(blank.key.base, None);
    assert_ne!(head.key, parent.key);
}

#[test]
fn effective_path_handles_relative_absolute_and_missing_values() {
    let root = Path::new("/repo");
    assert_eq!(
        effective_path(root, Some("src/../app.ts")),
        Some(PathBuf::from("/repo/app.ts"))
    );
    assert_eq!(
        effective_path(root, Some("/other/app.ts")),
        Some(PathBuf::from("/other/app.ts"))
    );
    assert_eq!(effective_path(root, None), None);
}
