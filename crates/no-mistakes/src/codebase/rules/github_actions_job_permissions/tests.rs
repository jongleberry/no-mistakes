use super::{check, check_with_files_and_sources, diagnostics_with_files_and_sources, RULE_ID};
use crate::codebase::rules::source_store_for_files;
use crate::codebase::ts_source::discover_files;
use crate::config::v2::NoMistakesConfig;
use std::path::PathBuf;

fn fixture(scenario: &str) -> (PathBuf, NoMistakesConfig, Vec<PathBuf>) {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/github-actions-job-permissions/fixture")
            .join(scenario),
    );
    let config =
        serde_yaml::from_str(&std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap())
            .unwrap();
    let files = discover_files(&root, &[]);
    (root, config, files)
}

#[test]
fn include_and_exclude_limit_workflow_catalog() {
    let (root, config, files) = fixture("scope");
    let sources = source_store_for_files(&files);
    let findings = check_with_files_and_sources(&root, &config, &files, &sources).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].target.as_deref(), Some("selected"));
    assert!(findings[0].file.ends_with("selected.yml"));
}

#[test]
fn unknown_rule_options_fail_configuration() {
    let (root, mut config, files) = fixture("pass");
    let sources = source_store_for_files(&files);
    config.rules[0].options = serde_yaml::from_str("unrecognized: true").unwrap();
    let error = diagnostics_with_files_and_sources(&root, &config, &files, &sources, true)
        .err()
        .expect("unknown options should fail");
    assert!(error.to_string().contains("invalid options"), "{error}");
}

#[test]
fn custom_message_applies_to_definite_findings_and_unknown_advisories() {
    let (root, config, files) = fixture("custom");
    let sources = source_store_for_files(&files);
    let output =
        diagnostics_with_files_and_sources(&root, &config, &files, &sources, true).unwrap();
    assert_eq!(output.findings.len(), 1, "{:?}", output.findings);
    assert_eq!(output.advisories.len(), 1, "{:?}", output.advisories);
    for (finding, target) in [
        (&output.findings[0], "build"),
        (&output.advisories[0], "unanalyzable"),
    ] {
        assert_eq!(finding.rule, RULE_ID);
        assert!(finding.file.ends_with("mixed.yml"));
        assert!(finding.line > 0);
        assert_eq!(finding.target.as_deref(), Some(target));
        assert_eq!(
            finding.message,
            "Move the write scope to the job that needs it."
        );
    }
}

#[test]
fn unreadable_utf8_and_missing_sources_follow_policy_and_suppression() {
    let (root, mut config, mut files) = fixture("unreadable");
    files.push(root.join(".github/workflows/missing.yml"));
    let sources = source_store_for_files(&files);
    let raw = diagnostics_with_files_and_sources(&root, &config, &files, &sources, true).unwrap();
    assert_eq!(raw.findings.len(), 3, "{:?}", raw.findings);
    for (file, line) in [("invalid.yml", 2), ("disabled.yml", 3), ("missing.yml", 1)] {
        assert!(
            raw.findings
                .iter()
                .any(|finding| finding.file.ends_with(file)
                    && finding.line == line
                    && finding.target.as_deref() == Some("unanalyzable")),
            "missing {file}:{line}: {:?}",
            raw.findings
        );
    }
    let visible =
        diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap();
    assert_eq!(visible.findings.len(), 2, "{:?}", visible.findings);
    assert!(!visible
        .findings
        .iter()
        .any(|finding| finding.file.ends_with("disabled.yml")));
    config.rules[0].options = serde_yaml::from_str("unanalyzable: advise").unwrap();
    let advised =
        diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap();
    assert!(advised.findings.is_empty());
    assert_eq!(advised.advisories.len(), 2);
}

#[test]
fn file_catalog_and_public_dispatch_keep_suppression_boundaries() {
    let (root, config, files) = fixture("suppression");
    // The file-catalog API defers suppression to its request owner.
    let raw = super::check_with_files(&root, &config, &files).unwrap();
    assert_eq!(raw.len(), 4, "{raw:?}");
    let dispatched =
        crate::codebase::rules::run_filesystem_rules_with_config(&root, &config, &files).unwrap();
    assert_eq!(dispatched, check(&root, &config).unwrap());
    assert_eq!(dispatched.len(), 1);
    assert_eq!(dispatched[0].target.as_deref(), Some("visible"));
}
