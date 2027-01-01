use super::runner::{is_managed_runner, is_managed_runner_only, parse_runs_on_values};
use super::*;
use globset::GlobSet;
use no_mistakes_core::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::Path;

// Output cases moved to cli_rra_snapshot_no_git_identity_mutation.

fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    no_mistakes_core::codebase::rules::selected_files::check_complete_standalone(
        root,
        config,
        check_with_files_and_sources,
    )
}

fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
) -> Result<Vec<RuleFinding>> {
    diagnostics_prepared(root, config, files, sources, None, true).map(|result| result.findings)
}

fn check_file(
    path: &Path,
    root: &Path,
    exclude_set: &GlobSet,
    cond_set: &GlobSet,
    patterns: &[regex::Regex; 3],
) -> Vec<RuleFinding> {
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&[path.to_path_buf()]);
    no_mistakes_core::codebase::rules::read_language_source(&sources, path)
        .map_or_else(Vec::new, |source| {
            super::scan::check_source(path, root, exclude_set, cond_set, patterns, &source)
        })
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

fn empty_globset() -> GlobSet {
    GlobSet::empty()
}

fn patterns() -> [regex::Regex; 3] {
    build_patterns()
}

#[test]
fn is_managed_runner_only_all_managed() {
    let content = "runs-on: ubuntu-latest\nruns-on: macos-latest\n";
    assert!(is_managed_runner_only(content));
}

#[test]
fn is_managed_runner_only_mixed() {
    let content = "runs-on: ubuntu-latest\nruns-on: self-hosted\n";
    assert!(!is_managed_runner_only(content));
}

#[test]
fn is_managed_runner_only_none() {
    assert!(!is_managed_runner_only("no runners here\n"));
}

#[test]
fn is_managed_runner_only_quoted_single() {
    assert!(is_managed_runner_only("runs-on: 'ubuntu-latest'\n"));
}

#[test]
fn is_managed_runner_only_quoted_double() {
    assert!(is_managed_runner_only("runs-on: \"ubuntu-latest\"\n"));
}

#[test]
fn is_managed_runner_only_bracketed_list() {
    assert!(is_managed_runner_only(
        "runs-on: [ubuntu-latest, windows-latest]\n"
    ));
}

#[test]
fn is_managed_runner_only_bracketed_list_with_self_hosted() {
    assert!(!is_managed_runner_only(
        "runs-on: [ubuntu-latest, self-hosted]\n"
    ));
}

#[test]
fn parse_runs_on_values_trims_comments_quotes_and_empty_parts() {
    assert_eq!(
        parse_runs_on_values("[\"ubuntu-latest\", '', 'windows-latest'] # hosted"),
        vec!["ubuntu-latest".to_string(), "windows-latest".to_string()]
    );
}

#[test]
fn check_standalone_produces_no_findings_for_empty_dir() {
    let tmp = tempfile::tempdir().unwrap();
    let config = config_with_options("{}");
    let findings = check(tmp.path(), &config).unwrap();
    assert!(findings.is_empty());
}

#[test]
fn build_exclude_globset_with_patterns_works() {
    // Exercises lines 61-63: Glob::new succeeds and builder.add is called.
    let patterns = vec![
        "scripts/**".to_string(),
        ".github/workflows/*.yml".to_string(),
    ];
    let globset = build_exclude_globset(&patterns);
    assert!(globset.is_match("scripts/setup.sh"));
    assert!(globset.is_match(".github/workflows/ci.yml"));
    assert!(!globset.is_match("src/index.ts"));
}

#[test]
fn is_managed_runner_ubuntu_versioned() {
    assert!(is_managed_runner("ubuntu-22.04"));
    assert!(is_managed_runner("ubuntu-24.04"));
    assert!(is_managed_runner("ubuntu-24.04-arm"));
    assert!(is_managed_runner("ubuntu-slim"));
    assert!(is_managed_runner("ubuntu-22.04-slim"));
}

#[test]
fn is_managed_runner_macos_versioned() {
    assert!(is_managed_runner("macos-14"));
    assert!(is_managed_runner("macos-latest"));
    assert!(is_managed_runner("macos-13-xlarge"));
}

#[test]
fn is_managed_runner_windows_versioned() {
    assert!(is_managed_runner("windows-2022"));
    assert!(is_managed_runner("windows-2025"));
    assert!(is_managed_runner("windows-latest"));
}

#[test]
fn is_managed_runner_self_hosted_not_managed() {
    assert!(!is_managed_runner("self-hosted"));
    assert!(!is_managed_runner("arc-runner"));
    assert!(!is_managed_runner("custom-runner"));
}

#[test]
fn unreadable_file_returns_empty() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("nonexistent.sh");
    let findings = check_file(
        &path,
        tmp.path(),
        &empty_globset(),
        &empty_globset(),
        &patterns(),
    );
    assert!(findings.is_empty());
}

#[test]
fn has_shell_shebang_bash() {
    assert!(has_shell_shebang("#!/bin/bash\necho hi\n"));
    assert!(has_shell_shebang("#!/bin/sh\necho hi\n"));
    assert!(has_shell_shebang("#!/usr/bin/bash\necho hi\n"));
    assert!(has_shell_shebang("#!/usr/bin/env bash\necho hi\n"));
    assert!(has_shell_shebang("#!/usr/bin/env sh\necho hi\n"));
    assert!(has_shell_shebang("#!/usr/bin/env -S bash -e\necho hi\n"));
    assert!(has_shell_shebang(
        "#!/usr/bin/env -u OTHER -C /tmp -a mysh bash\necho hi\n"
    ));
    assert!(!has_shell_shebang("#!/usr/bin/env -u bash python3\n"));
    assert!(!has_shell_shebang("#!/usr/bin/env -C bash python3\n"));
    assert!(!has_shell_shebang("#!/usr/bin/env -a bash python3\n"));
}

#[test]
fn has_shell_shebang_none() {
    assert!(!has_shell_shebang("echo hi\n"));
    assert!(!has_shell_shebang(""));
}

fn allow_audit_config() -> NoMistakesConfig {
    NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str(
                "conditionallyAllowedWorkflows: ['dirty.yml', '*dirty.yml', 'clean.yml']",
            )
            .unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn allow_audit_tracks_raw_findings_and_all_overlapping_entries() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/no-git-identity-mutation/fixture/allow-audit");
    let files = vec![root.join("dirty.yml"), root.join("clean.yml")];
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    let findings =
        check_with_files_and_sources(&root, &allow_audit_config(), &files, &sources).unwrap();
    let stale: Vec<_> = findings
        .iter()
        .filter(|finding| finding.rule == "unused-allow-entry")
        .collect();
    assert_eq!(stale.len(), 1, "{findings:?}");
    assert_eq!(stale[0].target.as_deref(), Some("clean.yml"));
    assert_eq!(findings.len(), 1, "{findings:?}");
}

#[test]
fn allow_audit_requires_the_full_application_universe() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/no-git-identity-mutation/fixture/allow-audit");
    let inventory = vec![root.join("dirty.yml"), root.join("clean.yml")];
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&inventory);
    let config = config_with_options("conditionallyAllowedWorkflows: ['*.yml']");
    let findings = check_with_files_and_sources(&root, &config, &inventory[1..], &sources).unwrap();
    assert!(
        findings
            .iter()
            .all(|finding| finding.rule != "unused-allow-entry"),
        "{findings:?}"
    );
}

#[test]
fn unreadable_workflow_reports_only_the_read_failure() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/no-git-identity-mutation/fixture/allow-audit");
    let files = [root.join("missing.yml")];
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    let config = config_with_options("conditionallyAllowedWorkflows: ['missing.yml']");
    let findings = check_with_files_and_sources(&root, &config, &files, &sources).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].target.as_deref(), Some("unanalyzable"));
    assert_eq!(findings[0].file, "missing.yml");
}

#[test]
fn nested_scripts_behind_ordinary_launchers_still_report_identity_writes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../no-mistakes/fixtures/no-git-identity-ordinary-launchers");
    let path = root.join("script.sh");
    let findings = check_file(
        &path,
        &root,
        &empty_globset(),
        &empty_globset(),
        &patterns(),
    );
    assert_eq!(findings.len(), 37, "{findings:?}");
    assert_eq!(
        findings
            .iter()
            .map(|finding| finding.line)
            .collect::<Vec<_>>(),
        vec![
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 25, 26, 27,
            28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 23,
        ]
    );
}

#[test]
fn arguments_plainly_passed_as_data_do_not_report_identity_writes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../no-mistakes/fixtures/no-git-identity-ordinary-launchers-clean");
    let path = root.join("script.sh");
    let findings = check_file(
        &path,
        &root,
        &empty_globset(),
        &empty_globset(),
        &patterns(),
    );
    assert!(findings.is_empty(), "{findings:?}");
}
