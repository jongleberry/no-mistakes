use super::github_actions_host::NoMistakesActionsHost;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub(in crate::codebase::rules) use no_mistakes_rules_actions::job_timeouts::{
    Options, DEFAULT_INCLUDE,
};
pub use no_mistakes_rules_actions::job_timeouts::RULE_ID;
use no_mistakes_rules_actions::rules::job_timeouts as moved;
pub(super) use moved::partner_scope;
use std::path::{Path, PathBuf};

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    super::check_with_borrowed_source_store(root, config, files, check_with_files_and_sources)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    check_with_files_and_sources_deferred(root, config, files, sources, false)
}

pub fn check_with_files_and_sources_deferred(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    let host = NoMistakesActionsHost::new(root, config, sources);
    moved::check_with_files_and_sources_deferred(&host, files, defer_suppression)
}
