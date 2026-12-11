use anyhow::Result;
use no_mistakes::codebase::rules::test_no_duplicate_bodies::{TestBodySelection, RULE_ID};
use no_mistakes::codebase::ts_source::VisiblePathSnapshot;
use no_mistakes::config::v2::NoMistakesConfig;
use std::path::Path;
use std::sync::Arc;

pub fn prepare_test_body_selection(
    root: &Path,
    config: &NoMistakesConfig,
    snapshot: &VisiblePathSnapshot,
    session: &no_mistakes::codebase::analysis_session::AnalysisSession,
) -> Result<Arc<TestBodySelection>> {
    if !config.rule_configured(RULE_ID) {
        return Ok(Default::default());
    }
    let views = crate::check_discovery::discover_check_file_views_from_snapshot(
        root,
        config,
        &config.filesystem.skip_directories,
        crate::check_tasks::unique_exports_configured(config),
        snapshot,
    );
    let sources = snapshot.source_store_for(root);
    let selection = TestBodySelection::prepare(root, config, &views.filesystem, &sources)?;
    no_mistakes::ast::with_token_paths(Arc::clone(&selection.paths), || {
        sources.prepare_duplicate_body_suppressions(selection.paths.iter(), Some(session));
    });
    Ok(selection)
}
