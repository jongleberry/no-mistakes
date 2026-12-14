use super::{check, check_with_files, diagnostics_with_files_and_sources, RULE_ID};
use crate::codebase::rules::source_store_for_files;
use crate::codebase::ts_source::discover_files;
use crate::config::v2::NoMistakesConfig;
use std::path::PathBuf;

fn fixture(scenario: &str) -> (PathBuf, NoMistakesConfig, Vec<PathBuf>) {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/github-actions-secret-allowlist/fixture")
            .join(scenario),
    );
    let config =
        serde_yaml::from_str(&std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap())
            .unwrap();
    let files = discover_files(&root, &[]);
    (root, config, files)
}

#[test]
fn empty_options_report_nothing() {
    let (root, mut config, files) = fixture("pass");
    assert!(check(&root, &config).unwrap().is_empty());
    config.rules[0].options = serde_yaml::Value::Mapping(Default::default());
    assert!(check_with_files(&root, &config, &files).unwrap().is_empty());
}

#[test]
fn suppressions_and_custom_message_apply() {
    let (root, mut config, files) = fixture("suppression");
    let sources = source_store_for_files(&files);
    let raw = diagnostics_with_files_and_sources(&root, &config, &files, &sources, true).unwrap();
    assert_eq!(raw.findings.len(), 4, "{:?}", raw.findings);
    let visible = check(&root, &config).unwrap();
    assert_eq!(visible.len(), 1, "{visible:?}");
    assert_eq!(visible[0].target.as_deref(), Some("test"));

    config.rules[0].message = Some("Custom secret policy message.".to_owned());
    let custom = diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap();
    assert_eq!(custom.findings.len(), 1);
    assert_eq!(custom.findings[0].message, "Custom secret policy message.");
}

#[test]
fn missing_governed_workflow_follows_unanalyzable_policy() {
    let (root, mut config, mut files) = fixture("pass");
    files.push(root.join(".github/workflows/missing.yml"));
    config.rules[0].options = serde_yaml::from_str(
        "allowed:\n  .github/workflows/missing.yml: []\nunanalyzable: advise",
    )
    .unwrap();
    let sources = source_store_for_files(&files);
    let out = diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap();
    assert!(out.findings.is_empty());
    assert_eq!(out.advisories.len(), 1);
    assert!(out.advisories[0].file.ends_with("missing.yml"));
}

#[test]
fn invalid_options_fail_validation() {
    let (root, mut config, files) = fixture("pass");
    let sources = source_store_for_files(&files);
    for bad in [
        "unknownOption: true",
        "allowed:\n  ci.yml: []",
        "allowed:\n  .github/workflows/ci.yml: [BAD-NAME]",
    ] {
        config.rules[0].options = serde_yaml::from_str(bad).unwrap();
        let err = diagnostics_with_files_and_sources(&root, &config, &files, &sources, true)
            .err()
            .expect("invalid options must fail");
        assert!(err.to_string().contains(RULE_ID), "{err}");
    }
}
