use crate::codebase::rules::github_actions_host::NoMistakesActionsHost;
use crate::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_actions::rules::workflow_files::env_policy as moved;
use std::path::{Path, PathBuf};

pub use no_mistakes_rules_actions::env_policy::RULE_ID;
pub(crate) use no_mistakes_rules_actions::env_policy::compile;

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::super::source_store_for_files(all_files);
    check_with_files_and_sources(root, config, all_files, &sources, false)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    diagnostics_with_files_and_sources(root, config, all_files, sources, defer_suppression)
        .map(|output| output.findings)
}

pub(crate) fn check_with_files_sources_and_snapshot(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
    snapshot: &VisiblePathSnapshot,
) -> Result<Vec<RuleFinding>> {
    diagnostics_with_files_sources_and_snapshot(root, config, all_files, sources, defer_suppression, snapshot)
        .map(|output| output.findings)
}

pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let host = NoMistakesActionsHost::new(root, config, sources);
    moved::diagnostics_with_files_and_sources(&host, all_files, defer_suppression)
}

pub fn diagnostics_with_files_sources_and_snapshot(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
    snapshot: &VisiblePathSnapshot,
) -> Result<AnalysisDiagnostics> {
    let host = NoMistakesActionsHost::with_snapshot(root, config, sources, snapshot);
    moved::diagnostics_with_files_and_sources(&host, all_files, defer_suppression)
}
