use super::github_actions_host::NoMistakesActionsHost;
use crate::codebase::ts_source::{discover_files_from_visible, SourceStore, VisiblePathSnapshot};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub(super) use no_mistakes_rules_actions::download_integrity::compile_hosts;
pub use no_mistakes_rules_actions::download_integrity::RULE_ID;
use no_mistakes_rules_actions::rules::download_integrity as moved;
use std::path::{Path, PathBuf};

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let snapshot = VisiblePathSnapshot::new(root);
    let files = discover_files_from_visible(
        root,
        &config.filesystem.skip_directories,
        &snapshot.paths_for(root),
    );
    let sources = snapshot.source_store_for(root);
    check_with_snapshot(root, config, &files, &sources, &snapshot)
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let snapshot = VisiblePathSnapshot::from_paths(root, files);
    let sources = snapshot.source_store_for(root);
    check_with_snapshot(root, config, files, &sources, &snapshot)
}

pub(crate) fn check_with_snapshot(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    snapshot: &VisiblePathSnapshot,
) -> Result<Vec<RuleFinding>> {
    Ok(diagnostics_with_files_and_sources(root, config, files, sources, snapshot, true)?.findings)
}

#[doc(hidden)]
pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    snapshot: &VisiblePathSnapshot,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let host = NoMistakesActionsHost::with_snapshot(root, config, sources, snapshot);
    moved::diagnostics_with_files_and_sources(&host, files, defer_suppression)
}
