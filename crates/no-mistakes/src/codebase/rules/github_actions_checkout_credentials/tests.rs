use super::super::github_actions_workflow_files::gha_kind;
use super::{check, check_with_files, RULE_ID};
use crate::config::v2::schema::{RuleDef, RuleScope};
use crate::config::v2::NoMistakesConfig;
use std::path::{Path, PathBuf};

const WORKFLOW: &str = ".github/workflows/ci.yml";
const ACTION: &str = ".github/actions/local/action.yml";

pub(super) fn fixture_root(scenario: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/github-actions-checkout-credentials/fixture")
            .join(scenario),
    )
}

fn saved_config(root: &Path, name: &str) -> NoMistakesConfig {
    serde_yaml::from_str(&std::fs::read_to_string(root.join(name)).unwrap()).unwrap()
}

fn enabled_config() -> NoMistakesConfig {
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        ..Default::default()
    });
    config
}

#[test]
fn kind_selection_reports_missing_workflows() {
    assert_eq!(gha_kind(".github/workflows/ci.yml"), Some(false));
    assert!(gha_kind(".github/workflows/nested/ci.yaml").is_none());
    assert_eq!(gha_kind(ACTION), Some(true));
    assert_eq!(gha_kind(".github/actions/node/action.yaml"), Some(true));
    assert!(gha_kind(".github/workflows/ci.json").is_none());
    assert!(gha_kind(".github/actions/build/ci.yml").is_none());
    assert!(gha_kind("docs/ci.yml").is_none());
    let sources = crate::codebase::rules::source_store_for_files(&[]);
    let root = tempfile::tempdir().unwrap();
    let paths = [root.path().join("README.md"), root.path().join(WORKFLOW)];
    let (findings, failures) = super::super::github_actions_workflow_files::scan_yaml_files(
        root.path(),
        &paths,
        &sources,
        RULE_ID,
        &gha_kind,
        &|_, _, _, _| panic!("a missing source is not judged"),
    );
    assert!(findings.is_empty());
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].file, WORKFLOW);
    assert_eq!(failures[0].target.as_deref(), Some("unanalyzable"));
}

#[test]
fn omitted_options_run_and_unknown_options_are_rejected() {
    assert!(check_with_files(Path::new("."), &enabled_config(), &[])
        .unwrap()
        .is_empty());
    let mut config = enabled_config();
    config.rules[0].options = serde_yaml::from_str("nope: true").unwrap();
    let error = check_with_files(Path::new("."), &config, &[]).unwrap_err();
    assert!(error.to_string().contains("invalid options"), "{error}");
    assert!(error.to_string().contains(RULE_ID), "{error}");
}

#[test]
fn suppression_directives_hide_file_line_and_next_line() {
    let root = fixture_root("suppression");
    let config = saved_config(&root, ".no-mistakes.yml");
    let files: Vec<_> = [
        ".github/workflows/ci.yml",
        ".github/workflows/compact.yml",
        ".github/workflows/disabled.yml",
        ".no-mistakes.yml",
    ]
    .iter()
    .map(|name| root.join(name))
    .collect();
    let raw = check_with_files(&root, &config, &files).unwrap();
    assert_eq!(raw.len(), 6, "{raw:?}");
    let findings = crate::codebase::rules::run_filesystem_rules(&root, None).unwrap();
    assert_eq!(findings.len(), 2, "{findings:?}");
    let compact = findings
        .iter()
        .find(|finding| finding.file.ends_with("compact.yml"))
        .unwrap();
    let text = std::fs::read_to_string(root.join(".github/workflows/compact.yml")).unwrap();
    let line = text.lines().nth(compact.line - 1).unwrap();
    assert!(line.contains("uses: actions/checkout@v4"), "{line}");
    assert!(!line.trim_start().starts_with("echo"), "{line}");
}

#[test]
fn saved_default_branch_conventions_are_explicit_and_cannot_whitelist_pr_refs() {
    let root = fixture_root("ref-safety");
    for suffix in [
        "empty",
        "expression",
        "heads-empty",
        "pull-root",
        "pull",
        "type",
    ] {
        let name = format!(".no-mistakes.invalid-default-{suffix}.yml");
        let error = check(&root, &saved_config(&root, &name))
            .unwrap_err()
            .to_string();
        assert!(error.contains("defaultBranch"), "{error}");
        if suffix != "type" {
            assert!(
                error.contains("nonempty literal base branch name"),
                "{error}"
            );
        }
    }
}
