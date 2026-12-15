#[path = "selectors/extract_app/discovery.rs"]
mod discovery;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "selectors/tests/app.rs"]
mod tests_app;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "selectors/extract_app/tests.rs"]
mod extract_app_tests;

pub use no_mistakes_playwright::selectors::*;
use std::path::Path;

pub fn collect_app_selectors(
    frontend_root: &Path,
    attributes: &[String],
) -> anyhow::Result<Vec<AppSelector>> {
    collect_app_selectors_with_sources(frontend_root, attributes, None)
}

pub(crate) fn collect_app_selectors_with_sources(
    frontend_root: &Path,
    attributes: &[String],
    sources: Option<&crate::codebase::ts_source::SourceStore>,
) -> anyhow::Result<Vec<AppSelector>> {
    if !frontend_root.exists() {
        return Ok(Vec::new());
    }
    let candidates = discovery::source_file_candidates(frontend_root);
    let sources =
        sources.map(|store| store as &dyn no_mistakes_ts_analysis::source_access::SourceAccess);
    collect_app_selectors_from_candidates(candidates, attributes, sources)
}
