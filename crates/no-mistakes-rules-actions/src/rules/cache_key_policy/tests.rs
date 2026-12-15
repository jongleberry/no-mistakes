use super::super::tests::{
    discover_yaml_and_files, rule_fixture_root, TestActionsHost, TestConfig,
};
use super::{collect_config_errors, diagnostics_with_files_and_sources};
use crate::cache_key_policy::RULE_ID;
use std::path::{Path, PathBuf};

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
fn unreadable_workflow_bytes_are_reported() {
    let root = fixture("unreadable");
    let cfg = config("policy");
    let files = discover_yaml_and_files(&root);
    let host = TestActionsHost::new(&root, &cfg);
    let findings = diagnostics_with_files_and_sources(&host, &files, false)
        .unwrap()
        .findings;
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, ".github/workflows/broken.yml");
    assert_eq!(findings[0].line, 2);
    assert!(findings[0].message.contains("UTF-8"));
}

#[test]
fn empty_cache_list_is_a_config_error() {
    let root = fixture("policy");
    let cfg = config("invalid");
    let files = discover_yaml_and_files(&root);
    let host = TestActionsHost::new(&root, &cfg);
    let error = diagnostics_with_files_and_sources(&host, &files, false)
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains(RULE_ID), "{error}");
    assert!(error.contains("options.caches"), "{error}");
    assert!(
        error.contains("Expected a non-empty list of caches when forbiddenPaths is empty."),
        "{error}"
    );
}

#[test]
fn collect_config_errors_reports_filter_and_schema_errors() {
    let config: TestConfig = serde_yaml::from_str(
        r#"
rules:
  - rule: github-actions-cache-key-policy
    scope: repository
    include: ["[unclosed"]
    options:
      caches: true
"#,
    )
    .unwrap();
    let mut errors = Vec::new();
    let root = Path::new("/repo");
    let host = TestActionsHost::new(root, &config);
    collect_config_errors(&host, None, &mut errors);
    let joined = errors.join("\n");
    assert!(joined.contains("[unclosed"), "{joined}");
    assert!(joined.contains("options.caches"), "{joined}");
}
