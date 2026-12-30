use anyhow::Result;
use no_mistakes_core::codebase::rules::{source_store_for_files, target_roots};
use no_mistakes_core::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "shellcheck-runner";

mod candidates;
mod diagnostics;
mod execution;
pub use diagnostics::diagnostics_with_files_sources_and_snapshot;
use execution::run_shellcheck;
mod options;
pub(crate) use options::Options;
mod selection;

pub fn validate_rule(rule: &RuleDef, root: &Path) -> Result<()> {
    rule.strict_rule_options::<Options>()?
        .validate_paths(rule, root)
}

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let rules = config.rule_applications(RULE_ID);
    if rules.is_empty() {
        return Ok(Vec::new());
    }
    let snapshot = VisiblePathSnapshot::new(root);
    let mut files: Vec<_> = rules
        .into_iter()
        .flat_map(|rule| target_roots(root, config, rule))
        .flat_map(|target| snapshot.paths_for(&target).as_ref().clone())
        .collect();
    files.sort();
    files.dedup();
    let sources = source_store_for_files(&files);
    Ok(diagnostics_with_files_sources_and_snapshot(
        root, config, &files, &sources, &snapshot, false,
    )?
    .findings)
}

#[cfg(test)]
mod tests;
