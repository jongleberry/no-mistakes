use anyhow::Result;
use no_mistakes_core::codebase::rules::selected_files::run_filesystem_rule;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::banned_renamed_files::{scan, RULE_ID};
use std::path::{Path, PathBuf};

pub(crate) fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    run_filesystem_rule(root, config, None, RULE_ID, scan)
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    run_filesystem_rule(root, config, Some(all_files), RULE_ID, scan)
}
