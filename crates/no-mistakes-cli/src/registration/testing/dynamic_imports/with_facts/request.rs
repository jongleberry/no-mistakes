use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_sources_and_session, CheckFactPlan,
};
use no_mistakes_core::codebase::ts_source::{discover_files_from_visible, VisiblePathSnapshot};
use no_mistakes_core::config::v2::NoMistakesConfig;
use std::path::Path;
use std::sync::Arc;

pub fn check(
    root: &Path,
    config: &NoMistakesConfig,
    tsconfig_path: Option<&Path>,
) -> Result<Vec<super::RuleFinding>> {
    let session = AnalysisSession::new(no_mistakes_core::diagnostics::current());
    session.record_work("analysis.requests", 1);
    let visible = Arc::new(VisiblePathSnapshot::new(root));
    session.insert_visible_paths(root, Arc::clone(&visible));
    let files = discover_files_from_visible(
        root,
        &config.filesystem.skip_directories,
        &visible.paths_for(root),
    );
    let sources = visible.source_store_for(root);
    let (tsconfig, catalog) =
        super::tsconfig_catalog::for_files(root, config, tsconfig_path, &files, &sources)?;
    let catalog = Arc::new(catalog);
    let runner = no_mistakes_core::integration_tests::runner_config::prepare_dynamic_configs(
        root,
        config,
        &files,
        Arc::clone(&catalog),
        Arc::clone(&sources),
    );
    let facts = collect_check_facts_with_graph_files_playwright_sources_and_session(
        &session,
        root,
        (files.clone(), files),
        CheckFactPlan {
            imports: true,
            dynamic_imports: true,
            source: true,
            integration_runner_configs: Some(Arc::new(runner)),
            ..Default::default()
        },
        None,
        Arc::clone(&sources),
    );
    super::graph::check_with_prepared_facts_and_session(
        root, config, &tsconfig, &catalog, &facts, &session, &sources,
    )
}
