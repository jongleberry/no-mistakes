use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub(crate) mod diagnostics;

pub(in crate::codebase::rules) use no_mistakes_rules_actions::docker_build_secrets::Options;
pub use no_mistakes_rules_actions::docker_build_secrets::RULE_ID;

pub(in crate::codebase::rules) fn validate_rule(
    rule: &crate::config::v2::schema::RuleDef,
) -> Result<()> {
    let options: Options = rule.strict_rule_options()?;
    no_mistakes_rules_actions::docker_build_secrets::validate_options(&options)
}

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    super::check_sourced_standalone(root, config, check_with_files)
}

super::diagnostic_source_rule_entrypoints!();

pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    diagnostics::run(root, config, files, sources, defer_suppression)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
