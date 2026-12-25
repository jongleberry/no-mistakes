use super::*;
use no_mistakes::codebase::ts_source::{FileInventory, SourceStore};
use no_mistakes::config::v2::schema::RuleDef;
use std::sync::Arc;

#[test]
fn unrelated_rules_borrow_the_original_config_without_source_work() {
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: rules::BANNED_PATHS.to_owned(),
        ..Default::default()
    });
    let sources = Arc::new(SourceStore::new(Arc::new(FileInventory::from_paths(&[]))));
    let snapshot = no_mistakes::codebase::ts_source::VisiblePathSnapshot::new(Path::new("."));
    let prepared = rules::filesystem_dispatch::PreparedFilesystemRuleInputs {
        session: None,
        next_config_resolver: None,
        snapshot: &snapshot,
        vitest_catalog: None,
        sources: Arc::clone(&sources),
        workflow_documents: None,
        tsconfig_gate_project_inputs: None,
        config_path: None,
        dependency_graph: None,
    };
    let (remaining, diagnostics) = run(Path::new("."), &config, &[], &prepared, false).unwrap();
    assert!(matches!(remaining, Cow::Borrowed(original) if std::ptr::eq(original, &config)));
    assert!(diagnostics.findings.is_empty());
    assert!(diagnostics.advisories.is_empty());
    assert_eq!(sources.physical_read_count(), 0);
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
    let sources = Arc::new(SourceStore::new(Arc::new(FileInventory::from_paths(
        &files,
    ))));
    let snapshot = no_mistakes::codebase::ts_source::VisiblePathSnapshot::from_paths(&root, &files);
    let session = no_mistakes::codebase::analysis_session::AnalysisSession::new(None);
    session.enable_partial_checks();
    let prepared = rules::filesystem_dispatch::PreparedFilesystemRuleInputs {
        session: Some(&session),
        next_config_resolver: None,
        snapshot: &snapshot,
        vitest_catalog: None,
        sources: Arc::clone(&sources),
        workflow_documents: None,
        tsconfig_gate_project_inputs: None,
        config_path: None,
        dependency_graph: None,
    };
    let diagnostics =
        super::super::redirects::run(&root, &config, true, &files, prepared, None, false).unwrap();
    let failures = session.check_failures();
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert_eq!(failures[0].consumer, rules::PACKAGE_JSON_REQUIRED_FIELDS);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics.findings.iter().all(|finding| finding.rule
        == rules::PACKAGE_JSON_WORKSPACE_COVERAGE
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
