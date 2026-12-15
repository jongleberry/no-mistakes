use super::github_actions_host::NoMistakesActionsHost;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
pub(in crate::codebase::rules) use no_mistakes_rules_actions::cache_setup_policy::validate_options;
pub use no_mistakes_rules_actions::cache_setup_policy::{
    CacheKeyShape, Options, SetupDeadline, RULE_ID,
};
use no_mistakes_rules_actions::rules::cache_setup_policy as moved;
use std::path::{Path, PathBuf};

super::diagnostic_source_rule_entrypoints!();

#[doc(hidden)]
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
