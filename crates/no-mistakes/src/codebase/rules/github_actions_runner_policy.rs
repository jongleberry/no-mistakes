use super::github_actions_host::NoMistakesActionsHost;
use crate::codebase::ts_source::{FileInventory, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_actions::rules::runner_policy as moved;
pub use moved::{compile_exclude_paths, validate_rule};
pub use no_mistakes_rules_actions::runner_policy::RULE_ID;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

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
    moved::diagnostics_with_files_and_sources(&host, files, defer_suppression)
}

pub fn diagnostics_with_coverage(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<(AnalysisDiagnostics, bool)> {
    let host = NoMistakesActionsHost::new(root, config, sources);
    moved::diagnostics_with_coverage(&host, files, defer_suppression)
}

pub(crate) fn workflow_selected(
    root: &Path,
    path: &Path,
    exclude_paths: &globset::GlobSet,
) -> bool {
    let cfg = NoMistakesConfig::default();
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
    let host = NoMistakesActionsHost::new(root, &cfg, &sources);
    moved::workflow_selected(&host, path, exclude_paths)
}

pub(super) fn workflows_needing_runner_document(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<BTreeSet<PathBuf>> {
    let host = NoMistakesActionsHost::new(root, config, sources);
    moved::workflows_needing_runner_document(&host, files)
}

pub fn guard_selected_workflows(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
) {
    let host = NoMistakesActionsHost::new(root, config, sources);
    moved::guard_selected_workflows(&host, files);
}
