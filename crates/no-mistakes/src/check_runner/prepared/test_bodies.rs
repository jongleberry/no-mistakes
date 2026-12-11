use anyhow::Result;
use no_mistakes::codebase::rules::test_no_duplicate_bodies;
use no_mistakes::codebase::ts_source::VisiblePathSnapshot;
use no_mistakes::config::v2::NoMistakesConfig;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub fn prepare_test_body_paths(
    root: &Path,
    config: &NoMistakesConfig,
    snapshot: &VisiblePathSnapshot,
    session: &no_mistakes::codebase::analysis_session::AnalysisSession,
) -> Result<Arc<BTreeSet<PathBuf>>> {
    if !config.rule_configured(test_no_duplicate_bodies::RULE_ID) {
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
    let paths =
        test_no_duplicate_bodies::required_files(root, config, &views.filesystem, &sources)?;
    no_mistakes::ast::with_token_paths(Arc::clone(&paths), || {
        sources.prepare_duplicate_body_suppressions(paths.iter(), Some(session));
    });
    Ok(paths)
}
