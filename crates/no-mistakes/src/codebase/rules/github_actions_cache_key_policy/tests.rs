use super::*;
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    crate::test_support::rule_fixture_root(RULE_ID).join(name)
}

fn config(name: &str) -> NoMistakesConfig {
    let path = crate::test_support::rule_fixture_root(RULE_ID)
        .parent()
        .unwrap()
        .join(format!("configs/{name}.yml"));
    serde_yaml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn unreadable_workflow_bytes_are_reported() {
    let findings = check(&fixture("unreadable"), &config("policy")).unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, ".github/workflows/broken.yml");
    assert_eq!(findings[0].line, 2);
    assert!(findings[0].message.contains("UTF-8"));
}

#[test]
fn empty_cache_list_is_a_config_error() {
    let error = check(&fixture("policy"), &config("invalid"))
        .unwrap_err()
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
    let config: NoMistakesConfig = serde_yaml::from_str(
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
    super::collect_config_errors(root, None, &config, &mut errors);
    let config_path = root.join(".no-mistakes.yml");
    let mut with_location = Vec::new();
    super::collect_config_errors(root, Some(&config_path), &config, &mut with_location);
    assert_eq!(
        with_location,
        errors
            .iter()
            .map(|error| format!(".no-mistakes.yml: {error}"))
            .collect::<Vec<_>>()
    );
    let joined = errors.join("\n");
    assert!(joined.contains("[unclosed"), "{joined}");
    assert!(joined.contains("options.caches"), "{joined}");
}
