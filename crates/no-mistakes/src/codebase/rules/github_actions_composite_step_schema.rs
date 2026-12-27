use super::github_actions_host::NoMistakesActionsHost;
use crate::codebase::ts_source::{discover_files, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
pub use no_mistakes_actions_engine::ids::GITHUB_ACTIONS_COMPOSITE_STEP_SCHEMA as RULE_ID;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    let files = discover_files(&root, &config.filesystem.skip_directories);
    check_with_files(&root, config, &files)
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    super::check_with_borrowed_source_store(root, config, all_files, check_with_files_and_sources)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    check_with_files_and_sources_deferred(root, config, all_files, sources, false)
}

pub(crate) fn check_with_files_and_sources_deferred(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    let host = NoMistakesActionsHost::new(root, config, sources);
    (crate::codebase::rules::rule_set::actions().composite_step_schema.diagnostics)(&host, all_files, defer_suppression).map(|output| output.findings)
}
