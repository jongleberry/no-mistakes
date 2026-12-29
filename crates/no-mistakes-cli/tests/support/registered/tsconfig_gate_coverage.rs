use crate::codebase::rules::tsconfig_gate_coverage::*;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};
mod diagnostics_tests;
mod tests;

fn check_with_prepared(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    prepared: PreparedInputs<'_>,
) -> anyhow::Result<Vec<RuleFinding>> {
    no_mistakes_register_ops::tsconfig_gate::RULE.check_with_prepared(root, config, prepared)
}
