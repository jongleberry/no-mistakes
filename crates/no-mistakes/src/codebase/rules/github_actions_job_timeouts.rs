use super::github_actions_host::NoMistakesActionsHost;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
pub use no_mistakes_actions_engine::ids::GITHUB_ACTIONS_JOB_TIMEOUTS as RULE_ID;
pub(super) use no_mistakes_actions_engine::ids::JOB_TIMEOUTS_DEFAULT_INCLUDE as DEFAULT_INCLUDE;
use no_mistakes_rule_kernel::finding::RuleFinding;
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
    (crate::codebase::rules::rule_set::actions().job_timeouts.diagnostics)(&host, files, defer_suppression).map(|output| output.findings)
}

pub(super) fn partner_scope(
    rule: &crate::config::v2::schema::RuleDef,
    partner: &crate::config::v2::schema::RuleDef,
) -> bool {
    (super::rule_set::actions().job_timeouts_partner_scope)(rule, partner)
}
