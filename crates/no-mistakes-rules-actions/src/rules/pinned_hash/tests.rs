use super::super::tests::{rule_fixture_root, TestActionsHost, TestConfig};
use super::*;
use no_mistakes_rule_kernel::config::rules::{RuleDef, RuleScope};
use no_mistakes_rule_kernel::paths::normalize_path;
use std::path::{Path, PathBuf};

fn check_file(
    path: &Path,
    root: &Path,
    exclude_set: &GlobSet,
    uses_re: &Regex,
    sha_re: &Regex,
    version_re: &Regex,
) -> Vec<RuleFinding> {
    let cfg = TestConfig::default();
    let host = TestActionsHost::new(root, &cfg);
    check_file_with_sources(
        &host,
        path,
        exclude_set,
        (uses_re, sha_re, version_re),
        false,
    )
}

fn fixture(path: &str) -> PathBuf {
    normalize_path(&rule_fixture_root(RULE_ID).join(path))
}

fn case_root(name: &str) -> PathBuf {
    fixture(&format!("cases/{name}"))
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

#[test]
fn non_workflow_yaml_not_checked() {
    let root = case_root("non-workflow-yaml");
    let path = root.join("config.yml");
    let (uses_re, sha_re, version_re) = build_patterns();
    let exclude_set = build_exclude_globset(&[]);
    let findings = check_file(&path, &root, &exclude_set, &uses_re, &sha_re, &version_re);
    assert!(
        findings.is_empty(),
        "non-workflow yaml should not be checked"
    );
}

#[test]
fn multiple_violations_reported() {
    let root = rule_fixture_root("file-input-analysis");
    let path = root.join(".github/workflows/multiple-unpinned.yml");
    let (uses_re, sha_re, version_re) = build_patterns();
    let findings = check_file(
        &path,
        &root,
        &build_exclude_globset(&[]),
        &uses_re,
        &sha_re,
        &version_re,
    );
    assert_eq!(findings.len(), 2, "expected 2 violations: {findings:?}");
}

#[test]
fn check_entry_point_scans_pass_fixture() {
    let root = fixture("pass");
    let cfg = config_with_options("{}");
    let host = TestActionsHost::new(&root, &cfg);
    let files = [root.join(".github/workflows/ci.yml")];
    let findings = check_with_files_sources_and_deferred_suppression(&host, &files, false).unwrap();
    assert!(findings.is_empty(), "unexpected findings: {findings:?}");
}

#[test]
fn non_yaml_extension_not_checked() {
    let root = case_root("non-yaml-extension");
    let path = root.join(".github/workflows/ci.sh");
    let (uses_re, sha_re, version_re) = build_patterns();
    let exclude_set = build_exclude_globset(&[]);
    let findings = check_file(&path, &root, &exclude_set, &uses_re, &sha_re, &version_re);
    assert!(
        findings.is_empty(),
        "non-yaml extension should not be checked"
    );
}

#[test]
fn composite_action_yaml_extension_checked() {
    let root = case_root("composite-action-yaml");
    let path = root.join(".github/actions/my-action/action.yaml");
    let (uses_re, sha_re, version_re) = build_patterns();
    let exclude_set = build_exclude_globset(&[]);
    let findings = check_file(&path, &root, &exclude_set, &uses_re, &sha_re, &version_re);
    assert_eq!(findings.len(), 1, "composite action.yaml must be checked");
}

#[test]
fn unreadable_file_reports_unanalyzable_input() {
    let root = fixture("pass");
    let path = root.join(".github/workflows/missing.yml");
    let (uses_re, sha_re, version_re) = build_patterns();
    let exclude_set = build_exclude_globset(&[]);
    let findings = check_file(&path, &root, &exclude_set, &uses_re, &sha_re, &version_re);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].target.as_deref(), Some("unanalyzable"));
}

#[test]
fn comment_parser_failure_falls_back_and_reports_unanalyzable() {
    let root = case_root("many-comments");
    let path = root.join(".github/workflows/ci.yml");
    let (uses_re, sha_re, version_re) = build_patterns();
    let findings = check_file(
        &path,
        &root,
        &build_exclude_globset(&[]),
        &uses_re,
        &sha_re,
        &version_re,
    );
    assert!(
        findings
            .iter()
            .any(|finding| finding.message.contains("actions/checkout@v4")),
        "expected fallback pin finding, got {findings:?}"
    );
    assert!(
        findings
            .iter()
            .any(|finding| finding.target.as_deref() == Some("unanalyzable")),
        "expected unanalyzable diagnostic, got {findings:?}"
    );
}

#[test]
fn buffered_comments_within_limit_parse_cleanly() {
    let root = case_root("buffered-comments-clean");
    let path = root.join(".github/workflows/ci.yml");
    let (uses_re, sha_re, version_re) = build_patterns();
    let findings = check_file(
        &path,
        &root,
        &build_exclude_globset(&[]),
        &uses_re,
        &sha_re,
        &version_re,
    );
    assert!(findings.is_empty(), "unexpected findings: {findings:?}");
}
