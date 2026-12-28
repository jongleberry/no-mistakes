use crate::registration::quality::rust_manifest::required_fields::diagnostics_with_files_and_sources;
use crate::{codebase, config};
use codebase::rules::{source_store_for_files, RuleFinding};
use config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use no_mistakes_rules_quality::package_json_required_fields::RULE_ID;
use std::path::{Path, PathBuf};

fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &codebase::ts_source::SourceStore,
) -> anyhow::Result<Vec<RuleFinding>> {
    diagnostics_with_files_and_sources(root, config, files, sources, false)
        .map(|output| output.findings)
}

fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> anyhow::Result<Vec<RuleFinding>> {
    let sources = source_store_for_files(files);
    check_with_files_and_sources(root, config, files, &sources)
}

fn fixture(name: &str) -> PathBuf {
    codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/package-json-required-fields/fixture")
            .join(name),
    )
}

fn config_yaml() -> &'static str {
    r#"
private: true
type: module
license: UNLICENSED
requireScopedName: true
unscopedNameExceptions: [web]
mainWhenFileExists: index.mts
"#
}

fn config() -> NoMistakesConfig {
    NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str(config_yaml()).unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn malformed_and_unreadable_manifests_are_reported() {
    let root = fixture("unanalyzable");
    let files = [
        root.join("packages/broken/package.json"),
        root.join("packages/invalid-utf8/package.json"),
        root.join("packages/missing/package.json"),
    ];
    let findings = check_with_files(&root, &config(), &files).unwrap();
    assert_eq!(findings.len(), 3, "{findings:?}");
    assert!(findings
        .iter()
        .all(|finding| finding.target.as_deref() == Some("unanalyzable")));
}

fn allow_audit_config() -> NoMistakesConfig {
    NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str(
                "requireScopedName: true\nunscopedNameExceptions: ['used', 'used', '@scope/safe']",
            )
            .unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn allow_audit_tracks_raw_findings_and_all_overlapping_entries() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/package-json-required-fields/fixture/allow-audit");
    let files = vec![
        root.join("dirty/package.json"),
        root.join("clean/package.json"),
    ];
    let sources = source_store_for_files(&files);
    let findings =
        check_with_files_and_sources(&root, &allow_audit_config(), &files, &sources).unwrap();
    let stale: Vec<_> = findings
        .iter()
        .filter(|finding| finding.rule == "unused-allow-entry")
        .collect();
    assert_eq!(stale.len(), 1, "{findings:?}");
    assert_eq!(stale[0].target.as_deref(), Some("@scope/safe"));
    assert_eq!(findings.len(), 1, "{findings:?}");
}

#[test]
fn allow_audit_requires_the_full_application_universe() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/package-json-required-fields/fixture/allow-audit");
    let inventory = vec![
        root.join("dirty/package.json"),
        root.join("clean/package.json"),
    ];
    let sources = source_store_for_files(&inventory);
    let findings =
        check_with_files_and_sources(&root, &allow_audit_config(), &inventory[1..], &sources)
            .unwrap();
    assert!(findings
        .iter()
        .all(|finding| finding.rule != "unused-allow-entry"));
}

#[test]
fn allow_audit_is_silent_when_relevant_input_is_unreadable() {
    let root = fixture("allow-audit");
    let files = vec![root.join("missing/package.json")];
    let sources = source_store_for_files(&files);
    let findings =
        check_with_files_and_sources(&root, &allow_audit_config(), &files, &sources).unwrap();
    assert!(findings
        .iter()
        .all(|finding| finding.rule != "unused-allow-entry"));
}

#[test]
fn allow_audit_is_silent_when_manifest_parse_fails() {
    let root = fixture("allow-audit");
    let files = vec![root.join("broken/package.json")];
    let sources = source_store_for_files(&files);
    let findings =
        check_with_files_and_sources(&root, &allow_audit_config(), &files, &sources).unwrap();
    assert!(findings
        .iter()
        .all(|finding| finding.rule != "unused-allow-entry"));
}

#[test]
fn an_allow_entry_named_unanalyzable_is_still_a_hygiene_result() {
    let root = fixture("allow-audit");
    let mut config = allow_audit_config();
    config.rules[0].options = serde_yaml::from_str(
        "requireScopedName: true\nunscopedNameExceptions: [unanalyzable]\nunanalyzable: ignore",
    )
    .unwrap();
    let files = [root.join("clean/package.json")];
    let sources = source_store_for_files(&files);
    let output =
        diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap();
    assert_eq!(output.findings.len(), 1, "{:?}", output.findings);
    assert_eq!(output.findings[0].rule, "unused-allow-entry");
    assert_eq!(output.findings[0].target.as_deref(), Some("unanalyzable"));
}

#[test]
fn failing_required_fields_does_not_drop_other_filesystem_rules() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/package-json-workspace-coverage");
    let root = base
        .join("invalid-package-json-uncovered")
        .canonicalize()
        .unwrap();
    let config_path = base.join("configs/broken-required-fields-with-other-rule.yml");
    let config: NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(config_path).unwrap()).unwrap();
    let files = [
        root.join("package.json"),
        root.join("packages/bad/package.json"),
        root.join("packages/healthy/package.json"),
    ];
    let sources = std::sync::Arc::new(codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        codebase::ts_source::FileInventory::from_paths(&files),
    )));
    let snapshot = codebase::ts_source::VisiblePathSnapshot::from_paths(&root, &files);
    let session = codebase::analysis_session::AnalysisSession::new(None);
    session.enable_partial_checks();
    let prepared = codebase::rules::filesystem_dispatch::PreparedFilesystemRuleInputs {
        session: Some(&session),
        next_config_resolver: None,
        snapshot: &snapshot,
        vitest_catalog: None,
        sources: std::sync::Arc::clone(&sources),
        workflow_documents: None,
        tsconfig_gate_project_inputs: None,
        config_path: None,
        dependency_graph: None,
    };
    let diagnostics =
        no_mistakes_core::check_tasks::filesystem::redirects::run(
            &root, &config, true, &files, prepared, None, false,
        )
        .unwrap();
    let failures = session.check_failures();
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert_eq!(
        failures[0].consumer,
        codebase::rules::PACKAGE_JSON_REQUIRED_FIELDS
    );
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics.findings.iter().all(|finding| finding.rule
        == codebase::rules::PACKAGE_JSON_WORKSPACE_COVERAGE
        && finding.file == "packages/bad/package.json"));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("packages/bad")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("unanalyzable")));
}
