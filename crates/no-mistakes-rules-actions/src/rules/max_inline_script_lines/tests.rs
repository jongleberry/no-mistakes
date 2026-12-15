use super::super::tests::{
    discover_yaml_and_files, rule_fixture_root, TestActionsHost, TestConfig,
};
use super::check_with_files_sources_and_deferred_suppression;
use crate::max_inline_script_lines::RULE_ID;
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    rule_fixture_root(RULE_ID).join(name)
}

fn config(name: &str) -> TestConfig {
    let path = rule_fixture_root(RULE_ID)
        .parent()
        .unwrap()
        .join(format!("configs/{name}.yml"));
    serde_yaml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn standalone_discovers_workflows_and_composites() {
    let root = fixture("boundary");
    let cfg = config("three");
    let files = discover_yaml_and_files(&root);
    let host = TestActionsHost::new(&root, &cfg);
    let findings = check_with_files_sources_and_deferred_suppression(&host, &files, false).unwrap();
    assert_eq!(findings.len(), 5);
    assert_eq!(
        findings
            .iter()
            .filter(|finding| finding.file.contains("/actions/"))
            .count(),
        2
    );
}

#[test]
fn standalone_honors_yaml_script_key_suppressions() {
    let root = fixture("suppression");
    let cfg = config("three");
    let files = discover_yaml_and_files(&root);
    let host = TestActionsHost::new(&root, &cfg);
    assert!(
        check_with_files_sources_and_deferred_suppression(&host, &files, false)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn standalone_reports_unreadable_workflow_sources() {
    let root = fixture("unreadable");
    let cfg = config("three");
    let files = discover_yaml_and_files(&root);
    let host = TestActionsHost::new(&root, &cfg);
    let findings = check_with_files_sources_and_deferred_suppression(&host, &files, false).unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, ".github/workflows/broken.yml");
    assert_eq!(findings[0].line, 2);
    assert!(findings[0].message.contains("UTF-8"));
}

#[test]
fn standalone_rejects_nonpositive_limits() {
    let root = fixture("boundary");
    let cfg = config("invalid");
    let files = discover_yaml_and_files(&root);
    let host = TestActionsHost::new(&root, &cfg);
    let error =
        check_with_files_sources_and_deferred_suppression(&host, &files, false).unwrap_err();
    assert!(error
        .to_string()
        .contains("maxLines must be a positive integer"));
}
