use crate::{codebase, config};
use codebase::rules::source_store_for_files;
use config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use no_mistakes_register_quality::package_config::pnpm_release_age_policy::{
    bunfig::{is_valid_bun_duration, is_valid_minimum_release_age},
    diagnostics_with_files_and_sources,
    included_exclude::included_exclude,
    inputs,
    policy::{self, check_with_complete_names as policy_check, ExcludeEntry, Snapshot},
    scan, Options, RULE_ID,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::pnpm_release_age_policy::PermanentPackage;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> anyhow::Result<Vec<RuleFinding>> {
    let sources = source_store_for_files(files);
    diagnostics_with_files_and_sources(root, config, files, &sources, false)
        .map(|output| output.findings)
}

fn fixture(name: &str) -> PathBuf {
    codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/pnpm-release-age-policy/fixture")
            .join(name),
    )
}

fn options_yaml() -> &'static str {
    r#"
permanentPackages:
  - name: acme-lib
    reason: first-party
  - name: '@acme/core'
    reason: first-party
temporarySelectors:
  - demo-temporary-package@9.9.9
scopedPrefixes:
  - '@acme/'
"#
}

fn rule_config() -> NoMistakesConfig {
    NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str(options_yaml()).unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn bunfig_config(bunfig_path: &str) -> NoMistakesConfig {
    serde_yaml::from_str(&format!(
        "version: 2\nrules:\n  - rule: {RULE_ID}\n    scope: repository\n    options:\n      bunfigPath: {bunfig_path}\n      permanentPackages:\n        - name: acme-lib\n          reason: first-party\n"
    ))
    .unwrap()
}

fn files(root: &Path) -> Vec<PathBuf> {
    vec![
        root.join("pnpm-workspace.yaml"),
        root.join(".github/dependabot.yml"),
        root.join("package.json"),
        root.join("pnpm-lock.yaml"),
    ]
}

#[test]
fn missing_workspace_yaml_is_clean() {
    let dir = tempfile::tempdir().unwrap();
    let root = codebase::ts_resolver::normalize_path(dir.path());
    assert!(check_with_files(&root, &rule_config(), &[])
        .unwrap()
        .is_empty());
}

#[test]
fn scan_covers_invalid_json_and_non_npm_dependabot() {
    let root = fixture("invalid-json-and-non-npm-dependabot");
    let _ = check_with_files(&root, &rule_config(), &files(&root)).unwrap();
}

#[test]
fn bun_duration_validation() {
    for valid in ["1s", "30m", "72h", "3d", "2w"] {
        assert!(is_valid_bun_duration(valid), "{valid}");
    }
    for invalid in ["", "3", "d", "0d", "0s", "-3d", "3x", "3.5d", "3d1h", "abc"] {
        assert!(!is_valid_bun_duration(invalid), "{invalid}");
    }
    assert!(is_valid_minimum_release_age(Some(&toml::Value::Integer(
        259_200
    ))));
    assert!(!is_valid_minimum_release_age(Some(&toml::Value::Integer(
        0
    ))));
    assert!(!is_valid_minimum_release_age(Some(&toml::Value::Integer(
        -5
    ))));
    assert!(is_valid_minimum_release_age(Some(&toml::Value::String(
        "3d".to_string()
    ))));
    assert!(!is_valid_minimum_release_age(Some(&toml::Value::Boolean(
        true
    ))));
    assert!(!is_valid_minimum_release_age(None));
}

#[test]
fn workspace_yaml_and_bunfig_path_are_mutually_exclusive() {
    let opts = Options {
        workspace_yaml: Some("pnpm-workspace.yaml".to_string()),
        bunfig_path: Some("bunfig.toml".to_string()),
        ..Options::default()
    };
    let err = opts.validate().unwrap_err().to_string();
    assert!(err.contains("workspaceYaml") && err.contains("bunfigPath"));
    assert_eq!(opts.lockfile_path(), "bun.lock");
    assert_eq!(opts.exclude_key(), "minimumReleaseAgeExcludes");
}

#[test]
fn missing_explicit_bunfig_reports_unanalyzable() {
    let root = fixture("missing-input");
    let files = [root.join("package.json")];
    let sources = source_store_for_files(&files);
    let config = bunfig_config("requested-missing.toml");
    let diagnostics =
        diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap();
    assert!(
        diagnostics
            .findings
            .iter()
            .any(|finding| finding.target.as_deref() == Some("unanalyzable")),
        "{:?}",
        diagnostics.findings
    );
}

#[test]
fn non_string_bunfig_excludes_and_malformed_bun_lock_are_reported() {
    let root = fixture("bunfig-bad-excludes");
    let files = [
        root.join("bunfig.toml"),
        root.join("package.json"),
        root.join("bun.lock"),
    ];
    let sources = source_store_for_files(&files);
    let config = bunfig_config("bunfig.toml");
    let diagnostics =
        diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap();
    assert!(
        diagnostics
            .findings
            .iter()
            .any(|finding| finding.message.contains("entries must be strings")),
        "{:?}",
        diagnostics.findings
    );
    assert!(
        diagnostics
            .findings
            .iter()
            .any(|finding| finding.file == "bun.lock"
                && finding.target.as_deref() == Some("unanalyzable")),
        "{:?}",
        diagnostics.findings
    );
}

#[test]
fn conflict_entries_skip_exclude_drift() {
    let opts = Options {
        permanent_packages: vec![PermanentPackage {
            name: "acme-lib".to_string(),
            reason: "first-party".to_string(),
            pattern: None,
        }],
        ..Default::default()
    };
    let snapshot = Snapshot {
        exclude: vec![
            ExcludeEntry::Conflict,
            ExcludeEntry::Name("other".to_string()),
        ],
        cooldown: None,
        manifest_names: HashSet::new(),
        lockfile_keys: None,
        never_downloaded: HashSet::new(),
    };
    let messages = policy_check(&opts, &snapshot, true)
        .into_iter()
        .map(|issue| issue.message)
        .collect::<Vec<_>>();
    assert!(
        messages
            .iter()
            .all(|message| !message.contains("minimumReleaseAgeExclude")
                && !message.contains("other")),
        "{messages:?}"
    );
}

#[test]
fn unreadable_workspace_keeps_the_fallback_exclude_list() {
    let root = fixture("non-mapping-workspace");
    let path = root.join("pnpm-workspace.yaml");
    let sources = source_store_for_files(std::slice::from_ref(&path));
    let source = sources.read_path(&path).unwrap();
    let fallback = vec![ExcludeEntry::Name("kept".to_string())];
    let (entries, notes) = included_exclude(&root, &path, &source, &sources, fallback);
    assert!(notes.is_empty());
    assert!(matches!(entries.first(), Some(ExcludeEntry::Name(name)) if name == "kept"));
    let (entries, notes) = included_exclude(
        Path::new("/repo"),
        Path::new("/"),
        "",
        &sources,
        vec![ExcludeEntry::Name("kept".to_string())],
    );
    assert!(notes.is_empty());
    assert!(matches!(entries.first(), Some(ExcludeEntry::Name(name)) if name == "kept"));
}

#[test]
fn scan_returns_empty_without_a_workspace_file() {
    let sources = source_store_for_files(&[]);
    assert!(scan::scan(
        Path::new("/workspace"),
        &Options::default(),
        &[],
        &sources,
        &Default::default(),
    )
    .is_empty());
}

#[test]
fn scan_walks_exclude_cooldown_edges() {
    let root = fixture("exclude-cooldown-edges");
    let files = [
        no_mistakes_invocation::RepoPath::resolve_os_path(&root, "pnpm-workspace.yaml"),
        no_mistakes_invocation::RepoPath::resolve_os_path(&root, ".github/dependabot.yml"),
        no_mistakes_invocation::RepoPath::resolve_os_path(&root, "package.json"),
        no_mistakes_invocation::RepoPath::resolve_os_path(&root, "README.md"),
    ];
    let sources = source_store_for_files(&files);
    let _ = scan::scan(
        &root,
        &Options::default(),
        &files,
        &sources,
        &Default::default(),
    );
}

#[test]
fn missing_dependabot_source_reports_an_io_error() {
    let root = fixture("unreadable-lockfile");
    let missing =
        no_mistakes_invocation::RepoPath::resolve_os_path(&root, ".github/dependabot.yml");
    let sources = source_store_for_files(std::slice::from_ref(&missing));
    let error = inputs::cooldown(&sources, &missing)
        .err()
        .expect("the fixture has no Dependabot file");
    assert!(!error.contains("failed to parse YAML"), "{error}");
    assert_eq!(sources.yaml_parse_count(), 1);
}

mod input_shapes;
