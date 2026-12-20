use super::bunfig::{is_valid_bun_duration, is_valid_minimum_release_age};
use super::{diagnostics_with_files_and_sources, Options, RULE_ID};
use crate::config::v2::NoMistakesConfig;
use std::path::PathBuf;

fn bunfig_config(bunfig_path: &str) -> NoMistakesConfig {
    serde_yaml::from_str(&format!(
        "version: 2\nrules:\n  - rule: {RULE_ID}\n    scope: repository\n    options:\n      bunfigPath: {bunfig_path}\n      permanentPackages:\n        - name: acme-lib\n          reason: first-party\n"
    ))
    .unwrap()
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
    assert!(!is_valid_minimum_release_age(Some(&toml::Value::Integer(0))));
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
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/pnpm-release-age-policy/fixture/missing-input");
    let files = [root.join("package.json")];
    let sources = super::super::source_store_for_files(&files);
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
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/pnpm-release-age-policy/fixture/bunfig-bad-excludes");
    let files = [
        root.join("bunfig.toml"),
        root.join("package.json"),
        root.join("bun.lock"),
    ];
    let sources = super::super::source_store_for_files(&files);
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
