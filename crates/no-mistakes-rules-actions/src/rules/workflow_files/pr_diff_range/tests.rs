use super::diagnostics_with_files_and_sources;
use crate::pr_diff_range::{options, RULE_ID};
use crate::rules::tests::{TestActionsHost, TestConfig};
use no_mistakes_rule_kernel::config::rules::{RuleDef, RuleScope};
use no_mistakes_rule_kernel::paths::normalize_path;
use std::path::PathBuf;

#[test]
fn invalid_yaml_and_file_suppression_follow_policy() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-pr-diff-range/fixture/suppression");
    let root = normalize_path(&base);
    let files = vec![
        root.join("README.md"),
        root.join(".github/workflows/missing.yml"),
        root.join(".github/workflows/file-disabled.yml"),
        root.join(".github/workflows/suppressed.yml"),
    ];
    let config = TestConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            ..Default::default()
        }],
        ..Default::default()
    };
    let host = TestActionsHost::new(&root, &config);
    let out = diagnostics_with_files_and_sources(&host, &files, false).unwrap();
    assert_eq!(out.findings.len(), 2);
    assert!(out.findings.iter().any(|row| {
        row.file == ".github/workflows/missing.yml" && row.target.as_deref() == Some("unanalyzable")
    }));
}

#[test]
fn invalid_revision_pair_options_are_rejected() {
    let opts: options::Options =
        serde_yaml::from_str("revisionPairs:\n  - baseEnv: BASE\n    headEnv: BASE\n").unwrap();
    let result = options::validate_options(&opts);
    assert!(result.is_err());
}
