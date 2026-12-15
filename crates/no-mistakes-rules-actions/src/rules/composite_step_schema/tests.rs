use super::super::tests::{
    discover_yaml_and_files, rule_fixture_root, TestActionsHost, TestConfig,
};
use super::check_with_files_and_sources_deferred;
use crate::composite_step_schema::RULE_ID;
use no_mistakes_rule_kernel::config::rules::{RuleDef, RuleScope};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::normalize_path;
use std::path::{Path, PathBuf};

fn fixture(path: &str) -> PathBuf {
    rule_fixture_root(RULE_ID).join(path)
}

fn config_with_options(yaml: &str) -> TestConfig {
    TestConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str(yaml).unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn run_on_files(root: &Path, files: &[PathBuf], yaml: &str) -> Vec<RuleFinding> {
    let cfg = config_with_options(yaml);
    let host = TestActionsHost::new(root, &cfg);
    check_with_files_and_sources_deferred(&host, files, false).unwrap()
}

#[test]
fn check_entry_point_discovers_fail_fixture() {
    let root = fixture("fail");
    let files = discover_yaml_and_files(&root);
    let findings = run_on_files(&root, &files, "{}");
    assert!(
        findings
            .iter()
            .any(|finding| finding.target.as_deref() == Some("timeout-minutes")),
        "{findings:?}"
    );
}

#[test]
fn unreadable_file_produces_no_findings() {
    let root = Path::new("nonexistent-composite-step-root");
    let path = root.join(".github/actions/missing/action.yml");
    let findings = run_on_files(root, &[path], "{}");
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn invalid_include_glob_is_an_error() {
    let root = normalize_path(&fixture("cases/invalid-include-glob"));
    let path = root.join(".github/actions/ok/action.yml");
    let cfg = config_with_options("include: ['[']");
    let host = TestActionsHost::new(&root, &cfg);
    let err = check_with_files_and_sources_deferred(&host, &[path], false).unwrap_err();
    assert!(err.to_string().contains("unclosed"), "{err:#}");
}

#[test]
fn deferred_suppression_preserves_used_findings_without_inventing_stale_findings() {
    for (name, expected) in [("deferred-used", 1), ("deferred-stale", 0)] {
        let root = fixture(name);
        let files = vec![root.join(".github/actions/my-action/action.yml")];
        let cfg = config_with_options("{}");
        let host = TestActionsHost::new(&root, &cfg);
        assert!(check_with_files_and_sources_deferred(&host, &files, false)
            .unwrap()
            .is_empty());
        let raw = check_with_files_and_sources_deferred(&host, &files, true).unwrap();
        assert_eq!(raw.len(), expected, "{name}: {raw:?}");
    }
}
