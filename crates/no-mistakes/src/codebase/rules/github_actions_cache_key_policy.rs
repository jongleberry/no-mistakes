use super::github_actions_host::NoMistakesActionsHost;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
pub use no_mistakes_actions_engine::ids::GITHUB_ACTIONS_CACHE_KEY_POLICY as RULE_ID;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    super::check_sourced_standalone(&root, config, check_with_files)
}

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
    (crate::codebase::rules::rule_set::actions().cache_key_policy.diagnostics)(&host, files, defer_suppression)
}


pub(super) fn collect_application_errors(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
) -> Result<BTreeSet<String>> {
    let sources = super::source_store_for_files(&[]);
    let host = NoMistakesActionsHost::new(root, config, &sources);
    (crate::codebase::rules::rule_set::actions().cache_key_policy.collect_application_errors)(&host, rule)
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
    (super::rule_set::actions().cache_key_policy_prepared)(&host, files, session, defer_suppression)
}
