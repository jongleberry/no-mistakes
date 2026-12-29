use super::rule_set;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

pub const RULE_ID: &str = "rust-max-lines-per-file";

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    if config.rule_applications(RULE_ID).is_empty() {
        return Ok(Vec::new());
    }
    (rule_set::quality().rust_manifest.rust_standalone_check)(root, config, RULE_ID)
}
