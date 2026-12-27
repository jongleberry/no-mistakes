use super::github_actions_host::NoMistakesActionsHost;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_actions_engine::ids::GH_API_ARGUMENT_SAFETY as RULE_ID;

pub fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_access::complete_source_store_for_files(files);
    diagnostics_with_files_and_sources(root, config, files, &sources, false)
        .map(|output| output.findings)
}

pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let host = NoMistakesActionsHost::new(root, config, sources);
    (super::rule_set::actions().gh_api_argument_safety.diagnostics)(&host, files, defer_suppression)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
use super::rule_set::registration::actions::gh_api_argument_safety::{
    is_custom_action_manifest, is_shell_extension, validate_options, Options,
};
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
