use anyhow::Result;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

mod manifests;
mod scan;
pub mod workspace;

pub(crate) use no_mistakes_rules_quality::package_json_nested_workspace_coverage::Options;
pub use no_mistakes_rules_quality::package_json_nested_workspace_coverage::RULE_ID;

pub fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    scan::check_with_files_and_sources(root, config, all_files, sources)
}
