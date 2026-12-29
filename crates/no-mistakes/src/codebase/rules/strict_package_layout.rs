use super::rule_set;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "strict-package-layout";

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    if config.rule_applications(RULE_ID).is_empty() {
        return Ok(Vec::new());
    }
    (rule_set::quality().path_layout.strict_package_layout_check)(root, config)
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    if config.rule_applications(RULE_ID).is_empty() {
        return Ok(Vec::new());
    }
    (rule_set::quality()
        .path_layout
        .strict_package_layout_check_with_files)(root, config, all_files)
}
