use super::{
    check_with_files, diagnostics_with_files_and_sources, options::Options, RULE_ID,
};
use crate::codebase::rules::validate_options::validate_rule_options;
use crate::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig, Unanalyzable,
};
use std::path::{Path, PathBuf};

#[test]
fn saved_fixtures_report_only_unsound_ranges() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-pr-diff-range/fixture");
    let run = |name: &str, files: &[&str]| {
        let root = crate::codebase::ts_resolver::normalize_path(&base.join(name));
        let files: Vec<_> = files.iter().map(|file| root.join(file)).collect();
        let mut config = NoMistakesConfig::default();
        config.rules.push(RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            ..Default::default()
        });
        check_with_files(&root, &config, &files).unwrap().len()
    };
    let workflow = |file: &str| format!(".github/workflows/{file}");
    let report = [
        workflow("paired.yml"),
        workflow("pull.yml"),
        workflow("queue.yml"),
    ];
    assert_eq!(run("report", &[&report[0], &report[1], &report[2]]), 6);
    let pass = [
        workflow("pass.yml"),
        workflow("pull-only.yml"),
        workflow("push.yml"),
    ];
    assert_eq!(run("pass", &[&pass[0], &pass[1], &pass[2]]), 0);
}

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

    let mut repo_policy = config;
    repo_policy.unanalyzable = Some(Unanalyzable::Report);
    repo_policy.rules[0].options =
        serde_yaml::from_str("requireConsistentRevisionPairs: true").unwrap();
    let strict_root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/github-actions-pr-diff-range/fixture/consistent-pairs"),
    );
    let strict_files = vec![strict_root.join(".github/workflows/unanalyzable.yml")];
    let strict_sources = crate::codebase::rules::source_store_for_files(&strict_files);
    let strict_out = diagnostics_with_files_and_sources(
        &strict_root,
        &repo_policy,
        &strict_files,
        &strict_sources,
        true,
    )
    .unwrap();
    assert_eq!(strict_out.findings.len(), 2);
    assert!(strict_out.advisories.is_empty());
}

#[test]
fn invalid_revision_pair_options_are_rejected() {
    let opts: Options =
        serde_yaml::from_str("revisionPairs:\n  - baseEnv: BASE\n    headEnv: BASE\n").unwrap();
    assert!(super::validate_options(&opts).is_err());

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
