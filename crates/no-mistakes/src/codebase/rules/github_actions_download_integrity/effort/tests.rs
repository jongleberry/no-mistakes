use super::{check, check_with_files, indexed};
use super::RULE_ID;
use crate::config::v2::schema::{RuleDef, RuleScope};
use crate::config::v2::NoMistakesConfig;
use std::path::{Path, PathBuf};

fn fixture_root(scenario: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/github-actions-download-integrity/fixture")
            .join(scenario),
    )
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
fn omitted_options_run_and_unknown_options_are_rejected() {
    assert!(check_with_files(Path::new("."), &enabled_config(), &[])
        .unwrap()
        .is_empty());
    let mut config = enabled_config();
    config.rules[0].options = serde_yaml::from_str("nope: true").unwrap();
    let error = check_with_files(Path::new("."), &config, &[]).unwrap_err();
    assert!(error.to_string().contains("invalid options"), "{error}");
}

// Output cases moved to cli_gha_snapshot_download_integrity.

#[test]
fn suppression_directives_hide_file_line_and_next_line() {
    let root = fixture_root("suppression");
    let config =
        serde_yaml::from_str(&std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap())
            .unwrap();
    let files = ["ci.yml", "compact.yml", "disabled.yml"]
        .map(|name| root.join(".github/workflows").join(name));
    let raw = check_with_files(&root, &config, &files).unwrap();
    assert_eq!(raw.len(), 6, "{raw:?}");
    let findings = crate::codebase::rules::run_filesystem_rules(&root, None).unwrap();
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
    let text = std::fs::read_to_string(root.join(".github/workflows/compact.yml")).unwrap();
    let hidden = text.lines().nth(8).unwrap();
    assert!(hidden.contains("hidden.tgz"), "{hidden}");
    let kept = text.lines().nth(compact.line - 1).unwrap();
    assert!(kept.contains("kept.tgz"), "{kept}");
}

fn config_with_options(options: &str) -> NoMistakesConfig {
    let mut config = enabled_config();
    config.rules[0].options = serde_yaml::from_str(options).unwrap();
    config
}

#[test]
fn bad_host_and_helper_options_name_the_entry() {
    let host = check_with_files(
        Path::new("."),
        &config_with_options("trustedHosts: ['https://example.invalid']"),
        &[],
    )
    .unwrap_err();
    assert!(
        host.to_string()
            .contains("trustedHosts entry `https://example.invalid` is not a host"),
        "{host}"
    );
    let bracket = check_with_files(
        Path::new("."),
        &config_with_options("trustedHosts: ['[::1']"),
        &[],
    )
    .unwrap_err();
    assert!(
        bracket
            .to_string()
            .contains("trustedHosts entry `[::1` is not a host"),
        "{bracket}"
    );
    let helper = check_with_files(
        Path::new("."),
        &config_with_options("downloadHelpers: ['9bad']"),
        &[],
    )
    .unwrap_err();
    assert!(
        helper
            .to_string()
            .contains("downloadHelpers entry `9bad` is not a command name"),
        "{helper}"
    );
}

#[test]
fn shell_source_requires_tracked_membership_in_addition_to_matching_the_glob() {
    let source = fixture_root("shell-source");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let config: NoMistakesConfig = serde_yaml::from_str(
        &std::fs::read_to_string(source.join("../../configs/shell-source.yml")).unwrap(),
    )
    .unwrap();
    let find_scripts = || {
        check(fixture.path(), &config)
            .unwrap()
            .into_iter()
            .map(|finding| finding.file)
            .filter(|file| file.ends_with(".sh"))
            .collect::<Vec<_>>()
    };
    assert!(find_scripts().is_empty());
    crate::test_support::git_init(fixture.path());
    let tracked = ".github/actions/tool/install.sh";
    crate::test_support::git_add_force(fixture.path(), &[tracked]);
    assert_eq!(find_scripts(), [tracked]);
}

#[test]
fn invalid_shell_source_glob_identifies_the_rule_option() {
    let root = fixture_root("shell-source");
    let config: NoMistakesConfig = serde_yaml::from_str(
        &std::fs::read_to_string(root.join("../../configs/invalid-shell-source.yml")).unwrap(),
    )
    .unwrap();
    let error = check_with_files(&root, &config, &[]).unwrap_err();
    assert_eq!(
        error.to_string(),
        "github-actions-download-integrity shellSourceInclude contains invalid glob `[`",
    );
}

#[test]
fn shell_source_membership_ignores_unnormalized_file_spellings() {
    // Windows inventories mix `\` and `/`; a `.` component is the same
    // normalization gap on every platform.
    let index = std::sync::Arc::new(vec![
        no_mistakes_rule_kernel::paths::normalize_discovery_path(Path::new(
            "/repo/scripts/download.sh",
        )),
    ]);
    let indexes = [index];
    assert!(indexed(
        &indexes,
        Path::new("/repo/scripts/download.sh")
    ));
    assert!(indexed(
        &indexes,
        Path::new("/repo/scripts/./download.sh")
    ));
    assert!(!indexed(
        &indexes,
        Path::new("/repo/scripts/other.sh")
    ));
}
