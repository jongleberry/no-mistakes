use super::github_actions_host::NoMistakesActionsHost;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use no_mistakes_rules_actions::checkout_credentials::RULE_ID;
use no_mistakes_rules_actions::rules::checkout_credentials as moved;
pub(in crate::codebase::rules) use moved::Options;
use std::path::{Path, PathBuf};

pub(in crate::codebase::rules) fn validate_options(options: &Options) -> Result<()> {
    moved::validate_options(options, &|name| git2::Reference::is_valid_name(name))
}

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    super::selected_files::check_sourced_diagnostics_standalone(
        root,
        config,
        diagnostics_with_files_and_sources,
    )
}

super::diagnostic_source_rule_entrypoints!(true);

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
