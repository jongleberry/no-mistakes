use super::{check, check_json_impl, fixture_root, json};

#[test]
fn check_files_limits_native_report_and_rejects_empty_selection() {
    let root = fixture_root("partial");
    let result = check(json!({"root": root, "files": ["changed.test.ts"]}));
    assert_eq!(result["partial"], true);
    assert_eq!(result["rules"].as_array().unwrap().len(), 1, "{result}");
    assert_eq!(result["rules"][0]["file"], "changed.test.ts");
    assert_eq!(result["skippedRules"].as_array().unwrap().len(), 2);
    let error = check_json_impl(json!({"root": root, "files": []})).unwrap_err();
    assert!(error.reason.contains("at least one file"), "{error}");
}

#[test]
fn baseline_writer_rejects_named_files_at_runtime() {
    let options = json!({"root": fixture_root("partial"), "files": ["changed.test.ts"]});
    let error = super::super::write_check_baseline_json_impl(options).unwrap_err();
    assert!(error.reason.contains("writeCheckBaseline"), "{error}");
    assert!(error.reason.contains("files"), "{error}");
}
