use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;

use std::path::{Path, PathBuf};

mod manifests;
mod scan;
pub(super) mod workspace;

pub(crate) use no_mistakes_rules_quality::package_json_nested_workspace_coverage::Options;
pub use no_mistakes_rules_quality::package_json_nested_workspace_coverage::RULE_ID;
pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(all_files);
    check_with_files_and_sources(root, config, all_files, &sources)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<Vec<RuleFinding>> {
    scan::check_with_files_and_sources(root, config, all_files, sources)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
