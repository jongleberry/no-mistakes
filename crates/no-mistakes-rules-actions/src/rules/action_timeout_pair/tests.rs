use super::super::tests::{rule_fixture_root, TestActionsHost, TestConfig};
use super::{diagnostics_with_files_and_sources, scan};
use crate::action_timeout_pair::{compile_options, RULE_ID};
use no_mistakes_rule_kernel::config::rules::{RuleDef, RuleScope};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::normalize_path;
use std::path::PathBuf;

const OPTIONS: &str = r#"
uses:
  - ./.github/actions/setup-aws
  - aws-actions/configure-aws-credentials@
stepTimeoutMinutes: 2
nestedInput: action-timeout-s
nestedTimeoutSeconds: 90
forbidNestedInComposite: true
"#;

fn case_root(name: &str) -> PathBuf {
    normalize_path(&rule_fixture_root(RULE_ID).join("cases").join(name))
}

fn config(yaml: &str) -> TestConfig {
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

fn written_ci(name: &str) -> (PathBuf, PathBuf) {
    let root = case_root(name);
    let path = root.join(".github/workflows/ci.yml");
    (root, path)
}

fn scan_written(name: &str, defer_suppression: bool) -> Vec<RuleFinding> {
    let (root, path) = written_ci(name);
    let cfg = TestConfig::default();
    let host = TestActionsHost::new(&root, &cfg);
    let opts = compile_options(serde_yaml::from_str(OPTIONS).unwrap());
    scan::check_file(&host, &path, &opts, defer_suppression)
        .unwrap()
        .findings
}

fn check_written(name: &str, defer_suppression: bool) -> Vec<RuleFinding> {
    let (root, path) = written_ci(name);
    let cfg = config(OPTIONS);
    let host = TestActionsHost::new(&root, &cfg);
    diagnostics_with_files_and_sources(&host, std::slice::from_ref(&path), defer_suppression)
        .unwrap()
        .findings
}

#[test]
fn disable_file_comment_is_kept_when_deferred() {
    let suppressed = scan_written("disabled-third-party", false);
    assert!(suppressed.is_empty(), "{suppressed:?}");
    let deferred = scan_written("disabled-third-party", true);
    assert_eq!(deferred.len(), 1, "{deferred:?}");
    assert!(check_written("disabled-third-party", false).is_empty());
    assert_eq!(check_written("disabled-third-party", true).len(), 1);
}

#[test]
fn disable_next_line_on_uses_is_kept_when_deferred() {
    let source =
        std::fs::read_to_string(case_root("disable-next-line").join(".github/workflows/ci.yml"))
            .unwrap();
    let suppressed = scan_written("disable-next-line", false);
    assert!(suppressed.is_empty(), "{suppressed:?}");
    let deferred = scan_written("disable-next-line", true);
    assert_eq!(deferred.len(), 1, "{deferred:?}");
    let expected = source
        .lines()
        .position(|line| line.contains("uses:"))
        .map(|index| index + 1)
        .unwrap();
    assert_eq!(deferred[0].line, expected);
}
