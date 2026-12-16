use super::*;

#[test]
fn package_json_export_target_prefix_uses_supplied_line_for_invalid_condition() {
    let manifest = serde_json::from_str(include_str!("../../../../test-cases/rules/package-json-export-target-prefix/fixture/packages/prepare/package.json")).unwrap();
    let findings = check("package.json", &manifest, |_| Some(5));
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].line, 5);
    assert_eq!(findings[0].target.as_deref(), Some("/exports/./import"));
}
