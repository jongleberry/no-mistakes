use super::super::tests::{
    discover_yaml_and_files, rule_fixture_root, TestActionsHost, TestConfig,
};
use super::diagnostics_with_files_and_sources;
use crate::vitest_project_selection::RULE_ID;
use no_mistakes_rule_kernel::paths::normalize_path;

#[test]
fn diagnostics_scan_and_suppress_saved_fixture() {
    let root = normalize_path(&rule_fixture_root(RULE_ID).join("fail"));
    let config: TestConfig =
        serde_yaml::from_str(&std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap())
            .unwrap();
    let files = discover_yaml_and_files(&root);
    let host = TestActionsHost::new(&root, &config);
    let output = diagnostics_with_files_and_sources(&host, &files, false).unwrap();
    assert_eq!(output.findings.len(), 1);
    assert_eq!(output.findings[0].rule, RULE_ID);
}
