use super::{diagnostics_with_files_and_sources, RULE_ID};
use crate::codebase::rules::validate_options::validate_rule_options;
use crate::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::{Path, PathBuf};

#[test]
fn invalid_yaml_and_file_suppression_follow_policy() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-pr-diff-range/fixture/suppression");
    let root = crate::codebase::ts_resolver::normalize_path(&base);
    let files = vec![
        root.join("README.md"),
        root.join(".github/workflows/missing.yml"),
        root.join(".github/workflows/file-disabled.yml"),
        root.join(".github/workflows/suppressed.yml"),
    ];
    let config = NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            ..Default::default()
        }],
        ..Default::default()
    };
    let sources = crate::codebase::rules::source_store_for_files(&files[2..]);
    let out = diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap();
    assert_eq!(out.findings.len(), 2);
    assert!(out.findings.iter().any(|row| row.file == ".github/workflows/missing.yml"
        && row.target.as_deref() == Some("unanalyzable")));

    let dispatched = crate::codebase::rules::github_actions_workflow_files::dispatch::run(
        RULE_ID, &root, &config, &files, &sources, false,
    )
    .unwrap()
    .unwrap();
    assert_eq!(dispatched, out.findings);
}

#[test]
fn invalid_revision_pair_options_are_rejected_by_config_validator() {
    let cfg = NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str("revisionPairs:\n  - baseEnv: BASE\n    headEnv: BASE\n")
                .unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let result = validate_rule_options(Path::new("."), Path::new(".no-mistakes.yml"), &cfg, &|_| {
        None
    });
    assert!(result.is_err());
}
