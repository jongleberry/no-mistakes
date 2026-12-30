use crate::codebase::ts_source::{FileInventory, SourceStore};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const RULE_ID: &str = "ast-grep-ignore-freshness";

pub(crate) fn validate_rule(rule: &RuleDef) -> Result<()> {
    (super::rule_set::graph_policy()
        .lint_config
        .ast_grep_validate)(rule)
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(all_files)));
    check_with_files_and_sources(root, config, all_files, &sources)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    (super::rule_set::graph_policy().lint_config.ast_grep_check)(root, config, all_files, sources)
}
