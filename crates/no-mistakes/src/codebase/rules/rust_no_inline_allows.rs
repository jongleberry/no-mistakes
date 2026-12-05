use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

pub use no_mistakes_rules_quality::rust_source::NO_INLINE_ALLOWS as RULE_ID;

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    super::rust_rules_combined::standalone::check(root, config, RULE_ID)
}
