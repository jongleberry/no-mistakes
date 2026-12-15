use super::*;
use crate::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::PathBuf;

fn fixture(scenario: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-no-dependency-pins/fixture")
        .join(scenario)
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

#[test]
fn check_entry_point_uses_discovery() {
    let root = fixture("pass");
    let findings = super::check(&root, &config_with_options("{}")).unwrap();
    assert!(
        findings.iter().all(|finding| finding.rule == RULE_ID),
        "{findings:#?}"
    );
}

#[test]
fn honors_disable_comments() {
    let root = fixture("pass");
    let files = vec![
        root.join("src/line-disabled.test.mts"),
        root.join("src/file-disabled.test.mts"),
        root.join("src/next-line-disabled.test.mts"),
        root.join("src/next-line-disabled.test.tsx"),
    ];
    let mut findings = check_with_files(&root, &config_with_options("{}"), &files).unwrap();
    assert_eq!(findings.len(), 4, "{findings:#?}");
    let sources = super::super::source_store_for_files(&files);
    super::super::suppress_rule_findings_with_sources(&root, &mut findings, &sources);
    assert!(findings.is_empty(), "{findings:#?}");
}
