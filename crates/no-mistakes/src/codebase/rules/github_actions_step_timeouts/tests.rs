use super::*;
use crate::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};

fn fixture(scenario: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/github-actions-step-timeouts/fixture")
            .join(scenario),
    )
}

fn run_files(scenario: &str, options: &str, files: &[&str]) -> Vec<RuleFinding> {
    let root = fixture(scenario);
    let config = NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.into(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str(options).unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let files = files.iter().map(|file| root.join(file)).collect::<Vec<_>>();
    check_with_files(&root, &config, &files).unwrap()
}

#[test]
fn deferred_suppression_retains_findings_for_audit_reports() {
    for scenario in [
        "disable-file",
        "disable-line",
        "parallel-suppressed",
        "commented-job-suppressed",
    ] {
        let root = fixture(scenario);
        let files = [root.join(".github/workflows/ci.yml")];
        let sources = super::super::source_store_for_files(&files);
        let config = NoMistakesConfig {
            rules: vec![RuleDef {
                rule: RULE_ID.into(),
                scope: Some(RuleScope::Repository),
                options: serde_yaml::from_str("{}").unwrap(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let findings =
            check_with_files_and_sources(&root, &config, &files, &sources, true).unwrap();
        assert_eq!(findings.len(), 1, "{scenario}: {findings:?}");
    }
}

#[test]
fn allowances_for_unselected_workflows_are_not_stale() {
    let findings = run_files(
        "fail",
        "allow: [{step: '.github/workflows/excluded.yml#test#1', reason: legacy}]",
        &[],
    );
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn removed_workflow_file_reports_duplicates_without_false_stale_entries() {
    let options = r#"
allow:
  - step: ".github/workflows/deleted.yml#build#checkout"
    reason: "Former exception."
  - step: ".github/workflows/deleted.yml#build#checkout"
    reason: "Duplicate former exception."
"#;
    let findings = run_files("deleted-workflow", options, &[]);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0].message.contains("duplicate"));
}

#[test]
fn missing_workflow_source_is_skipped() {
    assert!(run_files("pass", "{}", &[".github/workflows/missing.yml"]).is_empty());
}

#[test]
fn invalid_yaml_and_config_errors_are_reported_at_adapter_boundary() {
    let bad_yaml = run_files("bad-yaml", "{}", &[".github/workflows/ci.yml"]);
    assert!(
        bad_yaml.iter().any(|f| f.message.contains("invalid YAML")),
        "{bad_yaml:?}"
    );
    let root = fixture("pass");
    let files = [root.join(".github/workflows/ci.yml")];
    let config = NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.into(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str("onlyConfiguredActions: true").unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    };
    assert!(check_with_files(&root, &config, &files).is_err());
}
