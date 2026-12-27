use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
pub use no_mistakes_actions_engine::ids::GITHUB_ACTIONS_SCRIPT_EXPRESSIONS as RULE_ID;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    super::check_sourced_standalone(&root, config, check_with_files)
}

super::diagnostic_source_rule_entrypoints!();

super::rule_set::action_diagnostics!(script_expressions);
