use super::check_with_prepared_facts_for_aggregate;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::rules::require_storybook_stories::PreparedStorybookCheck;
use no_mistakes_core::codebase::rules::source_store_for_files;
use no_mistakes_core::codebase::ts_resolver::TsConfigCatalog;
use no_mistakes_core::config::v2::NoMistakesConfig;
use std::path::Path;

#[test]
fn aggregate_storybook_reuses_the_scoped_tsconfig_catalog() {
    let prepared = include_str!("../prepared.rs");

    assert!(prepared.contains("ScopedImportResolver::new_in_session"));
    assert!(prepared.contains("prepared_tsconfig_catalog"));
    assert!(prepared.contains(".files()"));
    assert_eq!(
        prepared
            .matches("ScopedImportResolver::new_in_session")
            .count(),
        1
    );
}

#[test]
fn prepared_aggregate_returns_empty_diagnostics_when_unconfigured() {
    let root = Path::new(".");
    let config = NoMistakesConfig::default();
    let sources = source_store_for_files(&[]);
    let catalog = TsConfigCatalog::from_visible_and_sources(root, &[], &[], &sources);
    let shared = CheckFactMap::default();
    let session = AnalysisSession::new(None);
    let diagnostics = check_with_prepared_facts_for_aggregate(PreparedStorybookCheck {
        root,
        config: &config,
        prepared_tsconfig_catalog: &catalog,
        shared: &shared,
        inferred_roots: None,
        session: &session,
        defer_suppression: false,
        sources: &sources,
    })
    .unwrap();
    assert!(diagnostics.findings.is_empty());
    assert!(diagnostics.advisories.is_empty());
}
