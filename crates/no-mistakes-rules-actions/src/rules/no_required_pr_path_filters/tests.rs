use super::super::tests::{TestActionsHost, TestConfig};
use super::collect_config_errors;
use crate::no_required_pr_path_filters::RULE_ID;
use std::path::Path;

fn parse_config(yaml: &str) -> TestConfig {
    serde_yaml::from_str(yaml).expect("parse rule config")
}

#[test]
fn collect_config_errors_requires_non_empty_workflows_when_enabled() {
    for yaml in [
        r#"
rules:
  - rule: github-actions-no-required-pr-path-filters
    scope: repository
"#,
        r#"
rules:
  - rule: github-actions-no-required-pr-path-filters
    scope: repository
    options:
      workflows: []
"#,
    ] {
        let config = parse_config(yaml);
        let mut errors = Vec::new();
        let host = TestActionsHost::new(Path::new("/repo"), &config);
        collect_config_errors(&host, None, &mut errors);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains(RULE_ID), "{errors:?}");
        assert!(errors[0].contains("options.workflows"), "{errors:?}");
        assert!(errors[0].contains("[]"), "{errors:?}");
    }
}

#[test]
fn collect_config_errors_skips_disabled_rule() {
    let config = parse_config(
        r#"
rules:
  - rule: github-actions-no-required-pr-path-filters
    enabled: false
    scope: repository
"#,
    );
    let mut errors = Vec::new();
    let host = TestActionsHost::new(Path::new("/repo"), &config);
    collect_config_errors(&host, None, &mut errors);
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn collect_config_errors_reports_filter_schema_and_non_literal_errors() {
    let config = parse_config(
        r#"
rules:
  - rule: github-actions-no-required-pr-path-filters
    scope: repository
    include: ["[unclosed"]
    options:
      workflows: true
  - rule: github-actions-no-required-pr-path-filters
    scope: repository
    options:
      workflows:
        - .github/workflows/*.yml
        - scripts/ci.yml
"#,
    );
    let mut errors = Vec::new();
    let host = TestActionsHost::new(Path::new("/repo"), &config);
    collect_config_errors(&host, None, &mut errors);
    let joined = errors.join("\n");
    assert!(joined.contains("[unclosed"), "{joined}");
    assert!(joined.contains("options.workflows"), "{joined}");
    assert!(joined.contains(".github/workflows/*.yml"), "{joined}");
    assert!(joined.contains("scripts/ci.yml"), "{joined}");
}
