use super::dockerfile_budget::{BYTE_BUDGET_MESSAGE, MAX_DIAGNOSTIC_BYTES};
use super::suppressed_budget::SUPPRESSION_AUDIT_MESSAGE;
use super::workflow::YAML_IMAGE_FINDING_BUDGET_MESSAGE;
use super::*;
use crate::codebase::rules::github_actions_workflow_files::yaml_images::MAX_ALIAS_FINDING_BYTES;
use crate::codebase::ts_source::FileInventory;
use std::sync::Arc;

fn run_with_message(fixture: &str, file: &str, budget: usize, defer: bool) -> AnalysisDiagnostics {
    let fixtures = crate::test_support::rule_fixture_root(RULE_ID);
    let root = fixtures.join(fixture);
    let config_path = fixtures.parent().unwrap().join("configs/default.yml");
    let mut config: NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(config_path).unwrap()).unwrap();
    config.rules[0].message = Some("x".repeat(budget + 1));

    let files = vec![root.join(file)];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    diagnostics_with_files_and_sources(&root, &config, &files, &sources, defer).unwrap()
}

#[test]
fn oversized_custom_message_keeps_the_dockerfile_budget_marker_compact() {
    let diagnostics = run_with_message("main", "Dockerfile", MAX_DIAGNOSTIC_BYTES, false);
    assert_eq!(diagnostics.findings.len(), 1);
    assert!(diagnostics.findings[0].message.len() < 256);
    assert!(diagnostics.findings[0].message.ends_with(BYTE_BUDGET_MESSAGE));
}

#[test]
fn oversized_custom_message_keeps_the_yaml_alias_budget_marker_compact() {
    let diagnostics = run_with_message(
        "alias-finding-budget",
        ".github/workflows/ci.yml",
        MAX_ALIAS_FINDING_BYTES,
        false,
    );
    assert_eq!(diagnostics.findings.len(), 1);
    assert!(diagnostics.findings[0].message.len() < 256);
    assert!(diagnostics.findings[0].message.ends_with(YAML_IMAGE_FINDING_BUDGET_MESSAGE));
}

#[test]
fn oversized_custom_message_keeps_the_suppression_audit_marker_compact() {
    let diagnostics = run_with_message(
        "custom-message-suppressed",
        ".github/workflows/ci.yml",
        MAX_ALIAS_FINDING_BYTES,
        true,
    );
    assert_eq!(diagnostics.findings.len(), 1);
    assert_eq!(diagnostics.findings[0].message, SUPPRESSION_AUDIT_MESSAGE);
}
