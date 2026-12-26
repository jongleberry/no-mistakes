use super::github_actions_host::NoMistakesActionsHost;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
pub use no_mistakes_actions_engine::ids::GITHUB_ACTIONS_ACTION_INPUT_POLICY as RULE_ID;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(all_files);
    check_with_files_and_sources(root, config, all_files, &sources, false)
}

pub(super) fn collect_application_errors(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
) -> Result<BTreeSet<String>> {
    let sources = super::source_store_for_files(&[]);
    let host = NoMistakesActionsHost::new(root, config, &sources);
    (crate::codebase::rules::rule_set::actions().action_input_policy.collect_application_errors)(&host, rule)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    let host = NoMistakesActionsHost::new(root, config, sources);
    (crate::codebase::rules::rule_set::actions().action_input_policy.diagnostics)(&host, all_files, defer_suppression).map(|output| output.findings)
}
