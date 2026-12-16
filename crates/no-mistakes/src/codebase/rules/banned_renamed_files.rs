use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub(crate) use no_mistakes_rules_quality::banned_renamed_files::matching;
use no_mistakes_rules_quality::banned_renamed_files::scan;
pub use no_mistakes_rules_quality::banned_renamed_files::RULE_ID;
use std::path::{Path, PathBuf};

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    super::run_filesystem_rule(root, config, None, RULE_ID, scan)
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    super::run_filesystem_rule(root, config, Some(all_files), RULE_ID, scan)
}
