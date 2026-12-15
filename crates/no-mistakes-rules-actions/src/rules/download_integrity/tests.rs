use super::super::tests::{rule_fixture_root, TestActionsHost, TestConfig};
use super::*;
use no_mistakes_rule_kernel::config::rules::{RuleDef, RuleScope};
use no_mistakes_rule_kernel::paths::normalize_path;
use std::path::{Path, PathBuf};

fn fixture_root(scenario: &str) -> PathBuf {
    normalize_path(&rule_fixture_root(RULE_ID).join(scenario))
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

fn config_with_options(options: &str) -> TestConfig {
    let mut config = enabled_config();
    config.rules[0].options = serde_yaml::from_str(options).unwrap();
    config
}

#[test]
fn omitted_options_run_and_unknown_options_are_rejected() {
    let cfg = enabled_config();
    let host = TestActionsHost::new(Path::new("."), &cfg);
    assert!(diagnostics_with_files_and_sources(&host, &[], true)
        .unwrap()
        .findings
        .is_empty());

    let bad = config_with_options("nope: true");
    let host = TestActionsHost::new(Path::new("."), &bad);
    let Err(error) = diagnostics_with_files_and_sources(&host, &[], true) else {
        panic!("expected invalid options error");
    };
    assert!(error.to_string().contains("invalid options"), "{error}");
}

#[test]
fn suppression_directives_hide_file_line_and_next_line() {
    let root = fixture_root("suppression");
    let config: TestConfig =
        serde_yaml::from_str(&std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap())
            .unwrap();
    let files = ["ci.yml", "compact.yml", "disabled.yml"]
        .map(|name| root.join(".github/workflows").join(name));
    let host = TestActionsHost::new(&root, &config);
    let raw = diagnostics_with_files_and_sources(&host, &files, true)
        .unwrap()
        .findings;
    assert_eq!(raw.len(), 6, "{raw:?}");

    let findings = diagnostics_with_files_and_sources(&host, &files, false)
        .unwrap()
        .findings;
    assert_eq!(findings.len(), 2, "{findings:?}");
    let ci = findings
        .iter()
        .find(|finding| finding.file.ends_with("ci.yml"))
        .unwrap();
    assert!(ci.message.contains("step 2"), "{ci:?}");
    let compact = findings
        .iter()
        .find(|finding| finding.file.ends_with("compact.yml"))
        .unwrap();
    assert_eq!(compact.target.as_deref(), Some("b"));
    assert!(compact.message.contains("step 3"), "{compact:?}");
}

#[test]
fn bad_host_and_helper_options_name_the_entry() {
    for (opt, needle) in [
        (
            "trustedHosts: ['https://example.invalid']",
            "trustedHosts entry `https://example.invalid` is not a host",
        ),
        (
            "trustedHosts: ['[::1']",
            "trustedHosts entry `[::1` is not a host",
        ),
        (
            "downloadHelpers: ['9bad']",
            "downloadHelpers entry `9bad` is not a command name",
        ),
    ] {
        let cfg = config_with_options(opt);
        let host = TestActionsHost::new(Path::new("."), &cfg);
        let Err(error) = diagnostics_with_files_and_sources(&host, &[], true) else {
            panic!("expected option validation error for {opt}");
        };
        assert!(error.to_string().contains(needle), "{error}");
    }
}

#[test]
fn invalid_shell_source_glob_identifies_the_rule_option() {
    let root = fixture_root("shell-source");
    let config: TestConfig = serde_yaml::from_str(
        &std::fs::read_to_string(root.join("../../configs/invalid-shell-source.yml")).unwrap(),
    )
    .unwrap();
    let host = TestActionsHost::new(&root, &config);
    let Err(error) = diagnostics_with_files_and_sources(&host, &[], true) else {
        panic!("expected invalid glob error");
    };
    assert_eq!(
        error.to_string(),
        "github-actions-download-integrity shellSourceInclude contains invalid glob `[`",
    );
}

#[test]
fn shell_source_membership_ignores_unnormalized_file_spellings() {
    let index = Arc::new(vec![normalize_discovery_path(Path::new(
        "/repo/scripts/download.sh",
    ))]);
    let indexes = [index];
    assert!(indexed(&indexes, Path::new("/repo/scripts/download.sh")));
    assert!(indexed(&indexes, Path::new("/repo/scripts/./download.sh")));
    assert!(!indexed(&indexes, Path::new("/repo/scripts/other.sh")));
}

#[test]
fn dot_prefixed_shell_source_include_matches_tracked_scripts() {
    let root = fixture_root("shell-source");
    let script = normalize_discovery_path(&root.join(".github/actions/tool/install.sh"));
    let files = vec![script.clone()];
    let mut results = [
        ("./.github/actions/**/*.sh", Vec::new()),
        (".github/actions/**/*.sh", Vec::new()),
    ];
    for (pattern, out) in &mut results {
        let config = config_with_options(&format!("shellSourceInclude: ['{pattern}']"));
        let mut host = TestActionsHost::new(&root, &config);
        host.git_index = vec![script.clone()];
        *out = diagnostics_with_files_and_sources(&host, &files, true)
            .unwrap()
            .findings;
    }
    assert_eq!(results[0].1.len(), 1, "{:?}", results[0].1);
    assert_eq!(results[0].1, results[1].1);
}
