use super::github_actions_host::NoMistakesActionsHost;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::{file_diagnostics::AnalysisDiagnostics, finding::RuleFinding};
pub use no_mistakes_actions_engine::ids::CONTAINER_IMAGE_POLICY as RULE_ID;
use std::path::{Path, PathBuf};

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    super::check_sourced_standalone(&root, config, check_with_files)
}

super::diagnostic_source_rule_entrypoints!();

pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let host = NoMistakesActionsHost::new(root, config, sources);
    (super::rule_set::actions().container_image_policy.diagnostics)(&host, files, defer_suppression)
}


/// Prepared evaluation that audits exception entries for staleness.
pub fn diagnostics_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let host = NoMistakesActionsHost::new(root, config, sources);
    (super::rule_set::actions().container_image_policy_prepared)(&host, files, session, defer_suppression)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
use std::sync::Arc;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
