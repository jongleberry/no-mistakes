use super::super::tests::{
    discover_yaml_and_files, rule_fixture_root, TestActionsHost, TestConfig,
};
use super::diagnostics_with_files_and_sources;
use crate::secret_allowlist::RULE_ID;
use no_mistakes_rule_kernel::paths::normalize_path;
use std::path::PathBuf;

fn fixture(scenario: &str) -> (PathBuf, TestConfig, Vec<PathBuf>) {
    let root = normalize_path(&rule_fixture_root(RULE_ID).join(scenario));
    let config =
        serde_yaml::from_str(&std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap())
            .unwrap();
    let files = discover_yaml_and_files(&root);
    (root, config, files)
}

#[test]
fn empty_options_report_nothing() {
    let (root, mut config, files) = fixture("pass");
    let host = TestActionsHost::new(&root, &config);
    assert!(diagnostics_with_files_and_sources(&host, &files, false)
        .unwrap()
        .findings
        .is_empty());
    config.rules[0].options = no_mistakes_rule_kernel::config::rules::RuleOptions::empty_mapping();
    let host2 = TestActionsHost::new(&root, &config);
    assert!(diagnostics_with_files_and_sources(&host2, &files, false)
        .unwrap()
        .findings
        .is_empty());
}

#[test]
fn suppressions_and_custom_message_apply() {
    let (root, mut config, files) = fixture("suppression");
    let host = TestActionsHost::new(&root, &config);
    let raw = diagnostics_with_files_and_sources(&host, &files, true).unwrap();
    assert_eq!(raw.findings.len(), 4, "{:?}", raw.findings);
    let visible = diagnostics_with_files_and_sources(&host, &files, false)
        .unwrap()
        .findings;
    assert_eq!(visible.len(), 1, "{visible:?}");
    assert_eq!(visible[0].target.as_deref(), Some("test"));

    config.rules[0].message = Some("Custom secret policy message.".to_owned());
    let custom_host = TestActionsHost::new(&root, &config);
    let custom = diagnostics_with_files_and_sources(&custom_host, &files, false).unwrap();
    assert_eq!(custom.findings.len(), 1);
    assert_eq!(
        custom.findings[0].message,
        format!("Custom secret policy message. {}", visible[0].message)
    );
}

#[test]
fn missing_governed_workflow_follows_unanalyzable_policy() {
    let (root, mut config, mut files) = fixture("pass");
    files.push(root.join(".github/workflows/missing.yml"));
    config.rules[0].options =
        serde_yaml::from_str("allowed:\n  .github/workflows/missing.yml: []\nunanalyzable: advise")
            .unwrap();
    let host = TestActionsHost::new(&root, &config);
    let out = diagnostics_with_files_and_sources(&host, &files, false).unwrap();
    assert!(out.findings.is_empty());
    assert_eq!(out.advisories.len(), 1);
    assert!(out.advisories[0].file.ends_with("missing.yml"));
}

#[test]
fn invalid_options_fail_validation() {
    let (root, mut config, files) = fixture("pass");
    for bad in [
        "unknownOption: true",
        "allowed:\n  ci.yml: []",
        "allowed:\n  .github/workflows/ci.yml: [BAD-NAME]",
    ] {
        config.rules[0].options = serde_yaml::from_str(bad).unwrap();
        let host = TestActionsHost::new(&root, &config);
        let err = diagnostics_with_files_and_sources(&host, &files, true)
            .err()
            .expect("invalid options must fail");
        assert!(err.to_string().contains(RULE_ID), "{err}");
    }
}
