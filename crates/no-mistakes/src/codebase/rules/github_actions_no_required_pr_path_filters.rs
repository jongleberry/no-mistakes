use super::github_actions_host::NoMistakesActionsHost;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use no_mistakes_rules_actions::no_required_pr_path_filters::RULE_ID;
use no_mistakes_rules_actions::rules::no_required_pr_path_filters as moved;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    super::check_sourced_standalone(root, config, check_with_files)
}

super::diagnostic_source_rule_entrypoints!();

pub(super) fn collect_application_errors(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
) -> Result<BTreeSet<String>> {
    let sources = super::source_store_for_files(&[]);
    let host = NoMistakesActionsHost::new(root, config, &sources);
    moved::collect_application_errors(&host, rule)
}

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
