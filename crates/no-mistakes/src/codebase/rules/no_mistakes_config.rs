use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

#[doc(hidden)]
pub mod field;
#[doc(hidden)]
pub mod paths;

pub const RULE_ID: &str = "no-mistakes-config";

pub(crate) fn validate_rule(rule: &RuleDef) -> Result<()> {
    (super::rule_set::graph_policy()
        .lint_config
        .no_mistakes_config_validate)(rule)
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(all_files);
    check_with_files_and_sources(root, config, all_files, &sources)
}

#[doc(hidden)]
pub fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    (super::rule_set::graph_policy()
        .lint_config
        .no_mistakes_config_check)(root, config, all_files, sources)
}
