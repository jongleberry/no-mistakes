use super::*;

#[test]
fn standalone_default_max_matches_the_prepared_rule_boundary() {
    let root = fixture_root("fail");
    let config = NoMistakesConfig {
        rules: vec![rule(Effort::Max, Unanalyzable::Report)],
        ..NoMistakesConfig::default()
    };
    let standalone = super::super::check(&root, &config).unwrap();
    assert!(!standalone.is_empty());
    assert_eq!(
        standalone,
        super::super::check_with_files(
            &root,
            &config,
            &[
                root.join(WORKFLOW),
                root.join(".github/workflows/compact.yml"),
                root.join(".github/actions/fetch/action.yml"),
            ],
        )
        .unwrap()
    );
}

#[test]
fn low_reports_unreadable_selected_workflow() {
    let root = fixture_root("effort-argv");
    // Missing inventory paths model a file removed after discovery; do not create it.
    let files = vec![root.join(".github/workflows/removed-after-discovery.yml")];
    assert!(!files[0].exists());
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    let config = NoMistakesConfig {
        rules: vec![rule(Effort::Low, Unanalyzable::Report)],
        ..NoMistakesConfig::default()
    };
    let result = diagnostics_with_files_and_sources(
        &root,
        &config,
        &files,
        &sources,
        &crate::codebase::ts_source::VisiblePathSnapshot::from_paths(&root, &files),
        false,
    )
    .unwrap();
    assert_eq!(result.findings.len(), 1);
    assert_eq!(
        result.findings[0].file,
        ".github/workflows/removed-after-discovery.yml"
    );
    assert_eq!(result.findings[0].target.as_deref(), Some("unanalyzable"));
    assert!(result.advisories.is_empty());
}
