use super::super::tests::{discover_yaml_and_files, TestActionsHost, TestConfig};
use super::super::workflow_files::{gha_kind, scan_yaml_files};
use super::diagnostics_with_files_and_sources;
use crate::checkout_credentials::RULE_ID;
use no_mistakes_rule_kernel::config::analysis_policy::Unanalyzable;
use no_mistakes_rule_kernel::config::rules::{RuleDef, RuleScope};
use no_mistakes_rule_kernel::paths::normalize_path;
use std::path::{Path, PathBuf};

const WORKFLOW: &str = ".github/workflows/ci.yml";
const ACTION: &str = ".github/actions/local/action.yml";

fn fixture_root(scenario: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/github-actions-checkout-credentials/fixture")
            .join(scenario),
    )
}

fn saved_config(root: &Path, name: &str) -> TestConfig {
    serde_yaml::from_str(&std::fs::read_to_string(root.join(name)).unwrap()).unwrap()
}

fn enabled_config() -> TestConfig {
    TestConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            ..Default::default()
        }],
        ..Default::default()
    }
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
    let root = Path::new("nonexistent-checkout-credentials-root");
    let cfg = TestConfig::default();
    let host = TestActionsHost::new(root, &cfg);
    let paths = [root.join("README.md"), root.join(WORKFLOW)];
    let (findings, failures) = scan_yaml_files(&host, &paths, RULE_ID, &gha_kind, &|_, _, _, _| {
        panic!("a missing source is not judged")
    });
    assert!(findings.is_empty());
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].file, WORKFLOW);
    assert_eq!(failures[0].target.as_deref(), Some("unanalyzable"));
}

#[test]
fn omitted_options_run_and_unknown_options_are_rejected() {
    let enabled = enabled_config();
    let host = TestActionsHost::new(Path::new("."), &enabled);
    assert!(diagnostics_with_files_and_sources(&host, &[], false)
        .unwrap()
        .findings
        .is_empty());
    let mut bad = enabled_config();
    bad.rules[0].options = serde_yaml::from_str("nope: true").unwrap();
    let bad_host = TestActionsHost::new(Path::new("."), &bad);
    let error = diagnostics_with_files_and_sources(&bad_host, &[], false)
        .err()
        .unwrap();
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
    let host = TestActionsHost::new(&root, &config);
    let raw = diagnostics_with_files_and_sources(&host, &files, true)
        .unwrap()
        .findings;
    assert_eq!(raw.len(), 6, "{raw:?}");
    let findings = diagnostics_with_files_and_sources(&host, &files, false)
        .unwrap()
        .findings;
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
        let cfg = saved_config(&root, &name);
        let host = TestActionsHost::new(&root, &cfg);
        let error = diagnostics_with_files_and_sources(&host, &[], false)
            .err()
            .unwrap()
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

#[test]
fn unreadable_sources_use_policy_and_retained_bytes_only_for_suppression() {
    let root = fixture_root("unreadable");
    let config = saved_config(&root, ".no-mistakes.yml");
    let files: Vec<_> = ["invalid.yml", "disabled.yml", "missing.yml"]
        .iter()
        .map(|file| root.join(".github/workflows").join(file))
        .collect();
    let mut host = TestActionsHost::new(&root, &config);
    for deferred in [false, true] {
        for policy in [
            Unanalyzable::Report,
            Unanalyzable::Advise,
            Unanalyzable::Ignore,
        ] {
            host.config.rules[0].options = serde_yaml::from_str("{}").unwrap();
            host.config.rules[0]
                .options
                .set("unanalyzable", policy)
                .unwrap();
            let output = diagnostics_with_files_and_sources(&host, &files, deferred).unwrap();
            let count = if deferred { 3 } else { 2 };
            assert_eq!(
                output.findings.len(),
                count * usize::from(policy == Unanalyzable::Report)
            );
            assert_eq!(
                output.advisories.len(),
                count * usize::from(policy == Unanalyzable::Advise)
            );
            for finding in output.findings.iter().chain(&output.advisories) {
                assert!(finding
                    .message
                    .contains("cannot read GitHub Actions source as UTF-8"));
                assert!(finding.message.contains("literal false"));
                assert_eq!(
                    finding.line,
                    if finding.file.ends_with("missing.yml") {
                        1
                    } else {
                        2
                    }
                );
            }
        }
    }
    assert_eq!(host.physical_read_count(), 3);
}

#[test]
fn invalid_scope_and_analysis_policy_are_errors_instead_of_clean_results() {
    let root = fixture_root("unanalyzable");
    let files = discover_yaml_and_files(&root);
    for (name, message) in [
        (".no-mistakes.invalid-include.yml", "include"),
        (".no-mistakes.invalid-policy.yml", "unanalyzable"),
    ] {
        let config = saved_config(&root, name);
        let host = TestActionsHost::new(&root, &config);
        let error = diagnostics_with_files_and_sources(&host, &files, false)
            .err()
            .expect("invalid configuration must fail");
        assert!(error.to_string().contains(message), "{error}");
    }
}

#[test]
fn standalone_check_filters_suppressions_without_changing_raw_dispatch() {
    let root = fixture_root("unanalyzable");
    let files = discover_yaml_and_files(&root);
    let known_root = fixture_root("suppression");
    let known_files = discover_yaml_and_files(&known_root);
    for (name, visible, raw) in [
        (".no-mistakes.yml", 20, 26),
        (".no-mistakes.advise.yml", 2, 2),
        (".no-mistakes.ignore.yml", 2, 2),
    ] {
        let config = saved_config(&root, name);
        let host = TestActionsHost::new(&root, &config);
        let findings = diagnostics_with_files_and_sources(&host, &files, false)
            .unwrap()
            .findings;
        assert_eq!(findings.len(), visible, "{findings:?}");
        assert!(findings
            .iter()
            .all(|finding| !finding.file.ends_with("suppression.yml")
                && !finding.file.ends_with("disabled.yml")
                && !finding.file.ends_with("suppressed.yml")));
        assert_eq!(
            diagnostics_with_files_and_sources(&host, &files, true)
                .unwrap()
                .findings
                .len(),
            raw
        );
        let known_host = TestActionsHost::new(&known_root, &config);
        let known = diagnostics_with_files_and_sources(&known_host, &known_files, false)
            .unwrap()
            .findings;
        assert_eq!(known.len(), 2, "{known:?}");
        assert!(known
            .iter()
            .any(|finding| finding.file.ends_with("ci.yml") && finding.message.contains("step 3")));
    }
}
