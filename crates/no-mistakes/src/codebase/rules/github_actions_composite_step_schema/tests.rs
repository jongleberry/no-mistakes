use super::*;
use crate::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::{Path, PathBuf};

pub(super) fn fixture(path: &str) -> PathBuf {
    crate::test_support::rule_fixture_root("github-actions-composite-step-schema").join(path)
}

fn config_with_options(yaml: &str) -> NoMistakesConfig {
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str(yaml).unwrap(),
        ..Default::default()
    });
    config
}

fn default_config() -> NoMistakesConfig {
    config_with_options("{}")
}

fn run_on_files(root: &Path, files: &[PathBuf], yaml: &str) -> Vec<RuleFinding> {
    check_with_files(root, &config_with_options(yaml), files).unwrap()
}

fn case_root(case: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(&fixture(&format!("cases/{case}")))
}

#[test]
fn check_entry_point_discovers_fail_fixture() {
    let root = fixture("fail");
    let findings = check(&root, &default_config()).unwrap();
    assert!(
        findings
            .iter()
            .any(|finding| finding.target.as_deref() == Some("timeout-minutes")),
        "{findings:?}"
    );
}

#[test]
fn unreadable_file_produces_no_findings() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join(".github/actions/missing/action.yml");
    let findings = run_on_files(tmp.path(), &[path], "{}");
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn invalid_include_glob_is_an_error() {
    let root = case_root("invalid-include-glob");
    let path = root.join(".github/actions/ok/action.yml");
    let err = check_with_files(&root, &config_with_options("include: ['[']"), &[path]).unwrap_err();
    assert!(err.to_string().contains("unclosed"), "{err:#}");
}
